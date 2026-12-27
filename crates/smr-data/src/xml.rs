use anyhow::{Context, Result, bail};
use roxmltree::{Document, Node};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug)]
pub enum DecodePolicy {
    StrictUtf8,
    ObservedGame,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum XmlEncoding {
    #[serde(rename = "utf-8")]
    Utf8,
    #[serde(rename = "windows-1252")]
    Windows1252,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct XmlElement {
    pub name: String,
    pub attributes: BTreeMap<String, String>,
    pub text: String,
    pub children: Vec<XmlElement>,
    pub tail: String,
}

impl XmlElement {
    pub fn child(&self, name: &str) -> Option<&Self> {
        self.children.iter().find(|n| n.name == name)
    }
    /// What a field says: all the text in it (MSXML), also that of an element inside:
    /// players wrote `<szTenderCar><szName>…</szName></szTenderCar>`.
    pub fn value(&self, name: &str) -> Option<&str> {
        let mut field = self.child(name)?;
        while let ("", [inside]) = (field.text.trim(), &field.children[..]) {
            field = inside;
        }
        Some(field.text.trim())
    }
    pub fn named<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Self> {
        self.children.iter().filter(move |n| n.name == name)
    }
    pub fn descendants<'a>(&'a self, name: &str, found: &mut Vec<&'a Self>) {
        if self.name == name {
            found.push(self);
        }
        for child in &self.children {
            child.descendants(name, found);
        }
    }
    pub fn number<T>(&self, field: &str) -> Result<Option<T>>
    where
        T: std::str::FromStr,
        T::Err: std::fmt::Display,
    {
        self.value(field).map(|s| s.parse().map_err(|e| anyhow::anyhow!("{}.{field}: invalid value {s:?}: {e}", self.name))).transpose()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct XmlFile {
    pub path: String,
    pub sha256: String,
    pub encoding: XmlEncoding,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub utf8_error_offset: Option<usize>,
    pub tree: XmlElement,
}

fn expanded(namespace: Option<&str>, local: &str) -> String {
    namespace.map_or_else(|| local.into(), |ns| format!("{{{ns}}}{local}"))
}

fn element(node: Node<'_, '_>) -> XmlElement {
    let tag = node.tag_name();
    let mut out = XmlElement {
        name: expanded(tag.namespace(), tag.name()),
        attributes: node.attributes().map(|a| (expanded(a.namespace(), a.name()), a.value().into())).collect(),
        text: String::new(),
        children: vec![],
        tail: String::new(),
    };
    for child in node.children() {
        if child.is_element() {
            out.children.push(element(child));
        } else if child.is_text() {
            let text = child.text().unwrap_or("");
            if let Some(last) = out.children.last_mut() {
                last.tail.push_str(text);
            } else {
                out.text.push_str(text);
            }
        }
    }
    out
}

/// Windows-1252 from 0x80 to 0x9F; the rest of it is as in Unicode.
pub const HIGH: [Option<char>; 32] = [
    Some('€'),
    None,
    Some('‚'),
    Some('ƒ'),
    Some('„'),
    Some('…'),
    Some('†'),
    Some('‡'),
    Some('ˆ'),
    Some('‰'),
    Some('Š'),
    Some('‹'),
    Some('Œ'),
    None,
    Some('Ž'),
    None,
    None,
    Some('‘'),
    Some('’'),
    Some('“'),
    Some('”'),
    Some('•'),
    Some('–'),
    Some('—'),
    Some('˜'),
    Some('™'),
    Some('š'),
    Some('›'),
    Some('œ'),
    None,
    Some('ž'),
    Some('Ÿ'),
];

fn windows_1252(raw: &[u8]) -> Result<String> {
    raw.iter()
        .enumerate()
        .map(|(i, &b)| {
            if (0x80..=0x9f).contains(&b) {
                HIGH[(b - 0x80) as usize].with_context(|| format!("Undefined Windows-1252 byte {b:#x} at byte {i}"))
            } else {
                Ok(char::from(b))
            }
        })
        .collect()
}

pub fn parse_xml(path: &str, raw: &[u8], policy: DecodePolicy) -> Result<XmlFile> {
    let (body, bom_bytes) = raw.strip_prefix(b"\xef\xbb\xbf").map_or((raw, 0), |b| (b, 3));
    let (text, encoding, utf8_error_offset) = match std::str::from_utf8(body) {
        Ok(s) => (s.to_owned(), XmlEncoding::Utf8, None),
        Err(error) => match policy {
            DecodePolicy::StrictUtf8 => bail!("{path}: {error}"),
            DecodePolicy::ObservedGame => (windows_1252(body)?, XmlEncoding::Windows1252, Some(bom_bytes + error.valid_up_to())),
        },
    };
    let doc = Document::parse(&text).with_context(|| format!("Invalid XML: {path}"))?;
    Ok(XmlFile {
        path: path.replace('\\', "/"),
        sha256: format!("{:x}", Sha256::digest(raw)),
        encoding,
        utf8_error_offset,
        tree: element(doc.root_element()),
    })
}
