use anyhow::{Context, Result, ensure};
pub mod tga;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::{BufReader, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArchiveEntry {
    pub name: String,
    pub timestamp: u64,
    pub size: u32,
    pub offset: u32,
}
#[derive(Clone, Debug)]
pub struct FpkArchive {
    pub path: PathBuf,
    pub size: u64,
    pub table_end: u64,
    pub entries: Vec<ArchiveEntry>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EntryInspection {
    #[serde(flatten)]
    pub entry: ArchiveEntry,
    pub prefix_sha256: String,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub header: Option<String>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArchiveInspection {
    pub path: String,
    pub size: u64,
    pub table_end: u64,
    pub entries: Vec<EntryInspection>,
}

fn u32le<R: Read>(input: &mut R) -> Result<u32> {
    let mut bytes = [0; 4];
    input.read_exact(&mut bytes)?;
    Ok(u32::from_le_bytes(bytes))
}

pub fn read_directory<R: Read + Seek>(input: &mut R) -> Result<(u64, u64, Vec<ArchiveEntry>)> {
    let size = input.seek(SeekFrom::End(0))?;
    input.seek(SeekFrom::Start(0))?;
    ensure!(u32le(input)? == 4, "Invalid FPK marker length");
    let mut marker = [0; 5];
    input.read_exact(&mut marker)?;
    ensure!(&marker == b"FPK_\0", "Invalid FPK marker");
    let count = u32le(input)? as u64;
    ensure!(count <= size.saturating_sub(13) / 24, "Impossible FPK directory count");
    let mut entries = Vec::with_capacity(count as usize);
    // counted here: asking the file for its position is a call to the system for every entry
    let mut table_end = 13;
    for _ in 0..count {
        let length = u32le(input)? as usize;
        table_end += 4;
        ensure!(length > 0 && length as u64 <= size.saturating_sub(table_end), "Invalid FPK name length");
        let mut name = vec![0; length];
        input.read_exact(&mut name)?;
        for byte in &mut name {
            *byte = byte.wrapping_sub(1);
        }
        ensure!(name.is_ascii(), "Unsupported non-ASCII FPK name");
        let name = String::from_utf8(name)?;
        ensure!(!name.contains(['/', '\\', ':', '\0']) && name != "." && name != "..", "Unsafe FPK name: {name}");
        let padding_size = (4 - length % 4) % 4;
        let mut padding = vec![0; padding_size];
        input.read_exact(&mut padding)?;
        if padding_size > 0 {
            ensure!(padding[0] == padding_size as u8 && padding[1..].iter().all(|&b| b == 0), "Invalid FPK name padding");
        }
        let mut timestamp = [0; 8];
        input.read_exact(&mut timestamp)?;
        let payload_size = u32le(input)?;
        let offset = u32le(input)?;
        table_end += (length + padding_size + 16) as u64;
        ensure!(u64::from(offset) + u64::from(payload_size) <= size, "FPK payload exceeds file");
        entries.push(ArchiveEntry { name, timestamp: u64::from_le_bytes(timestamp), size: payload_size, offset });
    }
    let mut end = table_end;
    let mut places = std::collections::HashSet::new();
    // (several names may stand for one payload)
    for entry in entries.iter().filter(|e| places.insert((e.offset, e.size))) {
        ensure!(u64::from(entry.offset) >= end, "FPK payloads overlap or enter directory");
        end = u64::from(entry.offset) + u64::from(entry.size);
    }
    Ok((size, table_end, entries))
}

impl FpkArchive {
    pub fn open(path: &Path) -> Result<Self> {
        let input = File::open(path).with_context(|| format!("Cannot open {}", path.display()))?;
        let mut input = BufReader::new(input);
        let (size, table_end, entries) = read_directory(&mut input).with_context(|| format!("Invalid archive {}", path.display()))?;
        Ok(Self { path: path.into(), size, table_end, entries })
    }
    pub fn read_entry(&self, index: usize) -> Result<Vec<u8>> {
        let entry = self.entries.get(index).context("No archive entry at index")?;
        let mut input = File::open(&self.path)?;
        ensure!(input.metadata()?.len() == self.size, "Archive changed since indexing");
        input.seek(SeekFrom::Start(u64::from(entry.offset)))?;
        let mut bytes = vec![0; entry.size as usize];
        input.read_exact(&mut bytes)?;
        Ok(bytes)
    }
    pub fn inspect(&self, root: &Path) -> Result<ArchiveInspection> {
        let mut input = File::open(&self.path)?;
        ensure!(input.metadata()?.len() == self.size, "Archive changed since indexing");
        let mut entries = Vec::with_capacity(self.entries.len());
        for entry in &self.entries {
            input.seek(SeekFrom::Start(u64::from(entry.offset)))?;
            let mut prefix = vec![0; entry.size.min(96) as usize];
            input.read_exact(&mut prefix)?;
            let name = entry.name.to_lowercase();
            let header = if [".nif", ".kf", ".kfm"].iter().any(|s| name.ends_with(s)) {
                Some(String::from_utf8_lossy(prefix.split(|&b| b == b'\n').next().unwrap_or(&[])).into_owned())
            } else {
                None
            };
            entries.push(EntryInspection { entry: entry.clone(), prefix_sha256: format!("{:x}", Sha256::digest(&prefix)), header });
        }
        Ok(ArchiveInspection {
            path: self.path.strip_prefix(root)?.to_string_lossy().replace('\\', "/"),
            size: self.size,
            table_end: self.table_end,
            entries,
        })
    }
}
