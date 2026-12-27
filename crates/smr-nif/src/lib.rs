//! Gamebryo NIF/KF reader driven by the niftools `nif.xml` schema (PyFFI 0.7.1.1 copy,
//! BSD licence in `NIFXML-LICENSE.txt`). Version 20.0.0.4 files carry no block sizes,
//! so every block is parsed field by field; a file parses only if all bytes line up.

pub mod expr;

use anyhow::{Context, Result, bail, ensure};
use expr::{Expr, version_number};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

const SCHEMA_XML: &str = include_str!("../nif.xml");

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Int(i64),
    Float(f32),
    /// Block link (`Ref`/`Ptr`); -1 means none.
    Link(i32),
    /// `char`/`byte` arrays and strings.
    Bytes(Vec<u8>),
    /// Fixed float compounds (Vector3, TexCoord, Color4, Quaternion, Matrix33 ...).
    Floats(Floats),
    /// Many of those, or of other small structures of numbers alone (Triangle, SkinWeight).
    Table(Table),
    List(Vec<Value>),
    Struct(Fields),
}

pub type Fields = Vec<(&'static str, Value)>;

/// A few numbers; those of up to four stand in place.
#[derive(Clone, Debug, PartialEq)]
pub enum Floats {
    Few(u8, [f32; 4]),
    Many(Box<[f32]>),
}

/// Rows of numbers: what a shape has for every vertex or triangle.
#[derive(Clone, Debug, PartialEq)]
pub struct Table {
    wide: usize,
    all: Vec<f32>,
}

impl Table {
    /// The rows, if they are of so many numbers.
    pub fn rows<const N: usize>(&self) -> &[[f32; N]] {
        if self.wide == N { self.all.as_chunks().0 } else { &[] }
    }
}

impl std::ops::Deref for Floats {
    type Target = [f32];

    fn deref(&self) -> &[f32] {
        match self {
            Self::Few(n, all) => &all[..usize::from(*n)],
            Self::Many(all) => all,
        }
    }
}

impl From<&[f32]> for Floats {
    fn from(all: &[f32]) -> Self {
        if all.len() > 4 {
            return Self::Many(all.into());
        }
        let mut few = [0.0; 4];
        few[..all.len()].copy_from_slice(all);
        Self::Few(all.len() as u8, few)
    }
}

/// What a type of the schema is.
#[derive(Clone, Copy, Debug)]
enum Kind {
    Basic(Basic),
    Floats(usize),
    /// Its place among `Schema::compounds`.
    Compound(usize),
    /// Whatever the structure is read with.
    Template,
    Unknown,
}

#[derive(Clone, Debug)]
struct Field {
    name: &'static str,
    ty: String,
    kind: Kind,
    template: Option<String>,
    of: Option<Kind>,
    arg: Option<Expr>,
    arr1: Option<Expr>,
    arr2: Option<Expr>,
    cond: Option<Expr>,
    vercond: Option<Expr>,
    ver1: Option<u32>,
    ver2: Option<u32>,
    userver: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Basic {
    Bool,
    U8,
    U16,
    I16,
    U32,
    I32,
    F32,
    Link,
    Line,
}

#[derive(Clone)]
struct Compound {
    fields: Vec<Field>,
    /// What it is made of if that is a few numbers, always the same.
    plain: Option<Vec<Basic>>,
}

impl Kind {
    /// The number it is, if it is one that an f32 keeps.
    fn number(self) -> Option<Basic> {
        match self {
            Self::Basic(b @ (Basic::U8 | Basic::U16 | Basic::I16 | Basic::F32)) => Some(b),
            _ => None,
        }
    }
}

impl Compound {
    fn new(fields: Vec<Field>) -> Self {
        let number = |f: &Field| f.kind.number().filter(|_| f.cond.is_none() && f.arr1.is_none());
        let plain = fields.iter().map(number).collect::<Option<Vec<_>>>().filter(|p| !p.is_empty());
        Self { fields, plain }
    }
}

#[derive(Clone)]
struct Object {
    inherit: Option<String>,
    fields: Vec<Field>,
}

#[derive(Clone)]
pub struct Schema {
    compounds: Vec<Compound>,
    objects: HashMap<String, Object>,
}

fn floats_of(name: &str) -> Option<usize> {
    Some(match name {
        "Vector3" | "Color3" => 3,
        "Vector4" | "Color4" | "Quaternion" | "QuaternionXYZW" => 4,
        "TexCoord" => 2,
        "Matrix33" => 9,
        "Matrix44" => 16,
        _ => return None,
    })
}

fn parse_fields(node: roxmltree::Node) -> Result<Vec<Field>> {
    let mut out = Vec::new();
    for a in node.children().filter(|c| c.has_tag_name("add")) {
        let attr = |k: &str| a.attribute(k);
        let ex = |k: &str| -> Result<Option<Expr>> { attr(k).map(|s| expr::parse(s).with_context(|| format!("{k}={s:?}"))).transpose() };
        out.push(Field {
            // (the schema is read once and stays)
            name: Box::leak(attr("name").context("field without name")?.into()),
            ty: attr("type").context("field without type")?.to_string(),
            kind: Kind::Unknown,
            template: attr("template").map(String::from),
            of: None,
            arg: ex("arg")?,
            arr1: ex("arr1")?,
            arr2: ex("arr2")?,
            cond: ex("cond")?,
            vercond: ex("vercond")?,
            ver1: attr("ver1").and_then(version_number),
            ver2: attr("ver2").and_then(version_number),
            userver: attr("userver").and_then(|s| s.parse().ok()),
        });
    }
    Ok(out)
}

impl Schema {
    fn load() -> Result<Self> {
        let doc = roxmltree::Document::parse_with_options(SCHEMA_XML, roxmltree::ParsingOptions { allow_dtd: true, ..Default::default() })?;
        let mut basics: HashMap<String, Basic> = [
            ("bool", Basic::Bool),
            ("byte", Basic::U8),
            ("char", Basic::U8),
            ("ushort", Basic::U16),
            ("Flags", Basic::U16),
            ("BlockTypeIndex", Basic::U16),
            ("short", Basic::I16),
            ("uint", Basic::U32),
            ("ulittle32", Basic::U32),
            ("FileVersion", Basic::U32),
            ("StringOffset", Basic::U32),
            ("StringIndex", Basic::U32),
            ("int", Basic::I32),
            ("float", Basic::F32),
            ("Ref", Basic::Link),
            ("Ptr", Basic::Link),
            ("HeaderString", Basic::Line),
            ("LineString", Basic::Line),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v))
        .collect();
        let mut enums = HashMap::new();
        let mut names = HashMap::new();
        let mut compounds = Vec::new();
        let mut objects = HashMap::new();
        for n in doc.root_element().children().filter(|n| n.is_element()) {
            let Some(name) = n.attribute("name") else {
                continue;
            };
            match n.tag_name().name() {
                "basic" => {
                    ensure!(basics.contains_key(name), "unhandled basic type {name}");
                }
                "enum" | "bitflags" => {
                    enums.insert(name.to_string(), n.attribute("storage").unwrap_or("uint").to_string());
                }
                "compound" => {
                    names.insert(name.to_string(), compounds.len());
                    compounds.push(parse_fields(n).with_context(|| name.to_string())?);
                }
                "niobject" => {
                    objects.insert(
                        name.to_string(),
                        Object {
                            inherit: n.attribute("inherit").map(String::from),
                            fields: parse_fields(n).with_context(|| name.to_string())?,
                        },
                    );
                }
                _ => {}
            }
        }
        basics.shrink_to_fit();
        let kind = |ty: &str| {
            let basic = |name: &str| basics.get(name).map(|b| Kind::Basic(*b));
            basic(ty)
                .or_else(|| basic(enums.get(ty)?))
                .or_else(|| floats_of(ty).map(Kind::Floats))
                .or_else(|| names.get(ty).map(|k| Kind::Compound(*k)))
                .unwrap_or(if ty == "TEMPLATE" { Kind::Template } else { Kind::Unknown })
        };
        for f in compounds.iter_mut().flatten().chain(objects.values_mut().flat_map(|o| &mut o.fields)) {
            (f.kind, f.of) = (kind(&f.ty), f.template.as_deref().map(kind));
        }
        Ok(Self { compounds: compounds.into_iter().map(Compound::new).collect(), objects })
    }

    /// With those fields alone that files of a version have.
    fn of(version: u32, user: u32) -> Result<&'static Self> {
        static ALL: Mutex<Vec<(u32, u32, &'static Schema)>> = Mutex::new(Vec::new());
        let mut all = ALL.lock().expect("no reader has failed here");
        if let Some(known) = all.iter().find(|a| (a.0, a.1) == (version, user)) {
            return Ok(known.2);
        }
        let has = |f: &Field| -> Result<bool> {
            if f.ver1.is_some_and(|v| version < v) || f.ver2.is_some_and(|v| version > v) || f.userver.is_some_and(|u| user != u) {
                return Ok(false);
            }
            let mut number = |name: &str| {
                Ok(match name {
                    "Version" => version as i64,
                    "User Version" => user as i64,
                    "User Version 2" => 0,
                    _ => bail!("{name} is not a version"),
                })
            };
            f.vercond.as_ref().map_or(Ok(true), |e| Ok(e.eval(&mut number)? != 0))
        };
        let mut own = Self::get().clone();
        for fields in own.compounds.iter_mut().map(|c| &mut c.fields).chain(own.objects.values_mut().map(|o| &mut o.fields)) {
            let kept: Vec<bool> = fields.iter().map(has).collect::<Result<_>>()?;
            let mut kept = kept.into_iter();
            fields.retain(|_| kept.next() == Some(true));
        }
        own.compounds.iter_mut().for_each(|c| *c = Compound::new(std::mem::take(&mut c.fields)));
        let own = Box::leak(Box::new(own));
        all.push((version, user, own));
        Ok(own)
    }

    pub fn get() -> &'static Schema {
        static S: OnceLock<Schema> = OnceLock::new();
        S.get_or_init(|| Schema::load().expect("embedded nif.xml must load"))
    }

    pub fn is_a(&self, ty: &str, base: &str) -> bool {
        let mut t = Some(ty);
        while let Some(name) = t {
            if name == base {
                return true;
            }
            t = self.objects.get(name).and_then(|o| o.inherit.as_deref());
        }
        false
    }
}

#[derive(Clone, Debug)]
pub struct Block {
    pub ty: String,
    pub fields: Fields,
}

#[derive(Clone, Debug)]
pub struct Nif {
    pub version: u32,
    pub user_version: u32,
    pub blocks: Vec<Block>,
    /// Where each block begins in the file.
    pub starts: Vec<usize>,
    pub roots: Vec<i32>,
}

struct Reader<'a> {
    b: &'a [u8],
    pos: usize,
    ver: u32,
    uv: u32,
    schema: &'static Schema,
    block_ty: String,
    /// Fields of the structures being read, innermost last.
    stack: Vec<Fields>,
    args: Vec<i64>,
}

fn as_int(v: &Value) -> i64 {
    match v {
        Value::Int(i) => *i,
        Value::Float(f) => *f as i64,
        Value::Link(l) => *l as i64,
        Value::List(l) => l.len() as i64,
        Value::Table(t) => (t.all.len() / t.wide) as i64,
        _ => 0,
    }
}

impl Reader<'_> {
    fn take(&mut self, n: usize) -> Result<&[u8]> {
        ensure!(self.pos + n <= self.b.len(), "read past end at {:#x}", self.pos);
        let s = &self.b[self.pos..self.pos + n];
        self.pos += n;
        Ok(s)
    }
    fn u32(&mut self) -> Result<u32> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into()?))
    }
    fn u16(&mut self) -> Result<u16> {
        Ok(u16::from_le_bytes(self.take(2)?.try_into()?))
    }
    fn f32(&mut self) -> Result<f32> {
        Ok(f32::from_le_bytes(self.take(4)?.try_into()?))
    }

    fn basic(&mut self, b: Basic) -> Result<Value> {
        Ok(match b {
            Basic::Bool => {
                if self.ver >= 0x04010001 {
                    Value::Int(self.take(1)?[0] as i64)
                } else {
                    Value::Int(self.u32()? as i64)
                }
            }
            Basic::U8 => Value::Int(self.take(1)?[0] as i64),
            Basic::U16 => Value::Int(self.u16()? as i64),
            Basic::I16 => Value::Int(self.u16()? as i16 as i64),
            Basic::U32 => Value::Int(self.u32()? as i64),
            Basic::I32 => Value::Int(self.u32()? as i32 as i64),
            Basic::F32 => Value::Float(self.f32()?),
            Basic::Link => Value::Link(self.u32()? as i32),
            Basic::Line => {
                let end = self.b[self.pos..].iter().position(|&c| c == b'\n').context("unterminated line")?;
                Value::Bytes(self.take(end + 1)?[..end].to_vec())
            }
        })
    }

    fn lookup(&self, name: &str) -> Result<i64> {
        Ok(match name {
            "Version" => self.ver as i64,
            "User Version" => self.uv as i64,
            "User Version 2" => 0,
            "ARG" => *self.args.last().unwrap_or(&0),
            _ => match self.stack.iter().rev().find_map(|fields| fields.iter().rev().find(|(n, _)| *n == name)) {
                Some((_, v)) => as_int(v),
                // (no field is called like a block)
                None => (self.schema.objects.contains_key(name) && self.schema.is_a(&self.block_ty, name)) as i64,
            },
        })
    }

    fn eval(&self, e: &Expr) -> Result<i64> {
        e.eval(&mut |s| self.lookup(s))
    }

    fn list_of(&self, name: &str) -> Option<Vec<i64>> {
        for fields in self.stack.iter().rev() {
            if let Some((_, v)) = fields.iter().rev().find(|(n, _)| *n == name) {
                return match v {
                    Value::List(l) => Some(l.iter().map(as_int).collect()),
                    _ => None,
                };
            }
        }
        None
    }

    fn read_one(&mut self, f: &Field, template: Option<Kind>, arg: i64) -> Result<Value> {
        let kind = if let Kind::Template = f.kind { template.context("TEMPLATE outside a template")? } else { f.kind };
        let fields = match kind {
            Kind::Basic(b) => return self.basic(b),
            Kind::Floats(n) => {
                let mut v = [0.0; 16];
                for (v, b) in v.iter_mut().zip(self.take(n * 4)?.chunks_exact(4)) {
                    *v = f32::from_le_bytes(b.try_into()?);
                }
                return Ok(Value::Floats(v[..n].into()));
            }
            Kind::Compound(k) => &self.schema.compounds[k].fields,
            _ => bail!("unknown type {} {:?}", f.ty, f.template),
        };
        self.stack.push(Vec::with_capacity(fields.len()));
        self.args.push(arg);
        let r = self.read_fields(fields, template);
        self.args.pop();
        let out = self.stack.pop().unwrap_or_default();
        r?;
        Ok(Value::Struct(out))
    }

    /// So many of what the field is made of.
    fn read_many(&mut self, n: usize, f: &Field, template: Option<Kind>, arg: i64) -> Result<Value> {
        let schema = self.schema;
        match f.kind {
            Kind::Floats(wide) => return self.table(n, &[Basic::F32; 16][..wide]),
            Kind::Compound(k) if let Some(made_of) = &schema.compounds[k].plain => return self.table(n, made_of),
            _ => {}
        }
        let mut list = Vec::with_capacity(n.min(65536));
        for _ in 0..n {
            list.push(self.read_one(f, template, arg)?);
        }
        Ok(Value::List(list))
    }

    /// So many rows of such numbers.
    fn table(&mut self, n: usize, made_of: &[Basic]) -> Result<Value> {
        let long = |b: &Basic| match b {
            Basic::U8 => 1,
            Basic::F32 => 4,
            _ => 2,
        };
        ensure!(!made_of.is_empty(), "a table of nothing");
        let bytes = self.take(n * made_of.iter().map(long).sum::<usize>())?;
        let mut all = Vec::with_capacity(n * made_of.len());
        if made_of.iter().all(|b| *b == Basic::F32) {
            all.extend(bytes.as_chunks().0.iter().map(|b| f32::from_le_bytes(*b)));
        } else {
            let mut at = 0;
            for b in (0..n).flat_map(|_| made_of) {
                let own = &bytes[at..at + long(b)];
                all.push(match b {
                    Basic::U8 => f32::from(own[0]),
                    Basic::F32 => f32::from_le_bytes(own.try_into()?),
                    Basic::I16 => f32::from(i16::from_le_bytes(own.try_into()?)),
                    _ => f32::from(u16::from_le_bytes(own.try_into()?)),
                });
                at += own.len();
            }
        }
        Ok(Value::Table(Table { wide: made_of.len(), all }))
    }

    fn read_fields(&mut self, fields: &[Field], template: Option<Kind>) -> Result<()> {
        for f in fields {
            if let Some(e) = &f.cond
                && self.eval(e)? == 0
            {
                continue;
            }
            let tmpl = f.of.filter(|k| !matches!(k, Kind::Template)).or(template);
            let arg = match &f.arg {
                Some(e) => self.eval(e)?,
                None => 0,
            };
            let value = match &f.arr1 {
                None => self.read_one(f, tmpl, arg)?,
                Some(a1) => {
                    let n = self.eval(a1)?;
                    ensure!((0..=10_000_000).contains(&n), "bad array size {n} for {}", f.name);
                    let n = n as usize;
                    let bytes = (f.ty == "char" || f.ty == "byte") && f.arr2.is_none();
                    if bytes {
                        Value::Bytes(self.take(n)?.to_vec())
                    } else {
                        let jagged = f.arr2.as_ref().and_then(|a| a.ident()).and_then(|s| self.list_of(s));
                        let wide = f.arr2.as_ref().filter(|_| jagged.is_none()).map(|a| self.eval(a)).transpose()?;
                        match (jagged, wide.map(|w| w as usize), f.kind.number()) {
                            (None, None, _) => self.read_many(n, f, tmpl, arg)?,
                            (None, Some(wide @ 1..), Some(b)) => self.table(n, &vec![b; wide])?,
                            (jagged, wide, _) => {
                                let mut list = Vec::with_capacity(n.min(65536));
                                for i in 0..n {
                                    let m =
                                        jagged.as_ref().map_or(wide, |r| r.get(i).map(|m| *m as usize)).context("jagged row missing")?;
                                    list.push(self.read_many(m, f, tmpl, arg)?);
                                }
                                Value::List(list)
                            }
                        }
                    }
                }
            };
            self.stack.last_mut().context("empty stack")?.push((f.name, value));
        }
        Ok(())
    }

    fn read_object(&mut self, ty: &str) -> Result<()> {
        let schema = self.schema;
        let obj = schema.objects.get(ty).with_context(|| format!("unknown block type {ty}"))?;
        if let Some(parent) = &obj.inherit {
            self.read_object(parent)?;
        }
        self.read_fields(&obj.fields, None)
    }
}

impl Nif {
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        let schema = Schema::get();
        let mut r = Reader { b: bytes, pos: 0, ver: 0, uv: 0, schema, block_ty: String::new(), stack: vec![Vec::new()], args: Vec::new() };
        r.basic(Basic::Line)?;
        let ver = r.u32()?;
        r.ver = ver;
        // (4.2.2 is what players' tools write, the game's own files are 20.0.0.4)
        ensure!(ver >= 0x0A000100 || ver == 0x04020200, "NIF version {ver:#x} not supported");
        let old = ver < 0x0A000100;
        if ver >= 0x14000003 {
            r.take(1)?;
        }
        // (the palms of a player's Arabia are of 10.0.1.0, before there was one)
        if ver >= 0x0A000108 {
            r.uv = r.u32()?;
        }
        r.schema = Schema::of(ver, r.uv)?;
        let num_blocks = r.u32()? as usize;
        ensure!(r.uv < 10, "Bethesda-style headers not supported");
        let num_types = if old { 0 } else { r.u16()? as usize };
        let mut types = Vec::with_capacity(num_types);
        for _ in 0..num_types {
            let len = r.u32()? as usize;
            types.push(String::from_utf8_lossy(r.take(len)?).into_owned());
        }
        let mut index = Vec::with_capacity(num_blocks);
        for _ in 0..if old { 0 } else { num_blocks } {
            index.push((r.u16()? & 0x7fff) as usize);
        }
        if ver >= 0x14020007 {
            r.take(4 * num_blocks)?;
        }
        if ver >= 0x14010003 {
            bail!("string tables (20.1+) not supported");
        }
        if !old {
            r.u32()?; // unknown int 2 / groups
        }
        let mut blocks = Vec::with_capacity(num_blocks.min(65536));
        let mut starts = Vec::new();
        for k in 0..num_blocks {
            let ty = if old {
                // each block begins with its name
                let len = r.u32()? as usize;
                String::from_utf8_lossy(r.take(len)?).into_owned()
            } else {
                types.get(index[k]).context("block type index")?.clone()
            };
            // (the reef is of 10.1.0.0, which has a zero before each block)
            if !old && ver <= 0x0A01006A {
                ensure!(r.u32()? == 0, "block {k} {ty}: no zero before it");
            }
            r.block_ty = ty.clone();
            r.stack = vec![Vec::new()];
            let start = r.pos;
            starts.push(start);
            r.read_object(&ty).with_context(|| format!("block {k} {ty} at {start:#x}"))?;
            blocks.push(Block { ty, fields: r.stack.pop().unwrap_or_default() });
        }
        let n = r.u32()? as usize;
        let mut roots = Vec::with_capacity(n);
        for _ in 0..n {
            roots.push(r.u32()? as i32);
        }
        ensure!(r.pos == bytes.len(), "{} trailing bytes after footer", bytes.len() - r.pos);
        Ok(Self { version: ver, user_version: r.uv, blocks, starts, roots })
    }
}

/// Field access helpers.
pub trait Get {
    fn get(&self, name: &str) -> Option<&Value>;
    fn int(&self, name: &str) -> i64 {
        self.get(name).map(as_int).unwrap_or(0)
    }
    fn float(&self, name: &str) -> f32 {
        match self.get(name) {
            Some(Value::Float(f)) => *f,
            Some(v) => as_int(v) as f32,
            None => 0.0,
        }
    }
    fn link(&self, name: &str) -> Option<usize> {
        match self.get(name) {
            Some(Value::Link(l)) if *l >= 0 => Some(*l as usize),
            _ => None,
        }
    }
    fn floats(&self, name: &str) -> &[f32] {
        match self.get(name) {
            Some(Value::Floats(f)) => f,
            _ => &[],
        }
    }
    fn list(&self, name: &str) -> &[Value] {
        match self.get(name) {
            Some(Value::List(l)) => l,
            _ => &[],
        }
    }
    /// The rows of a table, none if they are not of so many numbers.
    fn rows<const N: usize>(&self, name: &str) -> &[[f32; N]] {
        match self.get(name) {
            Some(Value::Table(t)) => t.rows(),
            _ => &[],
        }
    }
    /// `string` / `SizedString` value as text.
    fn text(&self, name: &str) -> String {
        fn bytes_of(v: &Value) -> Option<&[u8]> {
            match v {
                Value::Bytes(b) => Some(b),
                Value::Struct(f) => f.iter().find_map(|(_, v)| bytes_of(v)),
                _ => None,
            }
        }
        self.get(name).and_then(bytes_of).map(|b| String::from_utf8_lossy(b).trim_end_matches('\0').to_string()).unwrap_or_default()
    }
}

impl Get for Fields {
    fn get(&self, name: &str) -> Option<&Value> {
        self.iter().find(|(n, _)| *n == name).map(|(_, v)| v)
    }
}

impl Get for Value {
    fn get(&self, name: &str) -> Option<&Value> {
        match self {
            Value::Struct(f) => f.get(name),
            _ => None,
        }
    }
}

impl Get for Block {
    fn get(&self, name: &str) -> Option<&Value> {
        self.fields.get(name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schema_loads() {
        let s = Schema::get();
        assert!(s.objects.contains_key("NiTriShapeData"));
        assert!(s.is_a("NiTriShapeData", "NiGeometryData"));
    }

    #[test]
    fn a_header_says_what_its_version_has() {
        // from 10.0.1.8 on a number of the user stands before that of the blocks
        let empty = |ver: u32, user: &[u8]| {
            let mut b = b"NetImmerse File Format\n".to_vec();
            b.extend(ver.to_le_bytes());
            b.extend(user);
            b.extend([0; 4 + 2 + 4 + 4]); // blocks, kinds, groups, roots
            Nif::parse(&b)
        };
        assert!(empty(0x0A00_0100, &[]).is_ok());
        assert!(empty(0x0A01_0000, &[0; 4]).is_ok());
        assert!(empty(0x0A00_0100, &[0; 4]).is_err());
    }
}
