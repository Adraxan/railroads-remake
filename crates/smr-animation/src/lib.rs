//! Independently decoded animation manifests; no playback semantics inferred.
//!
//! Only the observed 2.0.0.0b prefix and type-5
//! transitions are supported. Unknown scalar fields remain explicit in the IR.

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};

const HEADER: &[u8] = b";Gamebryo KFM File Version 2.0.0.0b\n";

/// Raw IEEE-754 bits, including signed zero and NaN payloads.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Float32 {
    pub bits: u32,
}

impl Float32 {
    pub fn value(self) -> f32 {
        f32::from_bits(self.bits)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Transition {
    pub animation: i32,
    pub transition_type: i32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Animation {
    pub event_code: i32,
    pub kf_file_name: String,
    pub index: i32,
    pub transitions: Vec<Transition>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KfmManifest {
    pub unknown_byte: u8,
    pub nif_file_name: String,
    pub master: String,
    pub unknown_int_1: i32,
    pub unknown_int_2: i32,
    pub unknown_float_1: Float32,
    pub unknown_float_2: Float32,
    pub animations: Vec<Animation>,
    pub unknown_int_3: i32,
}

struct Reader<'a> {
    bytes: &'a [u8],
    cursor: usize,
}

impl<'a> Reader<'a> {
    fn remaining(&self) -> usize {
        self.bytes.len() - self.cursor
    }

    fn take(&mut self, length: usize) -> Result<&'a [u8]> {
        let end = self.cursor.checked_add(length).context("KFM size overflow")?;
        let value = self.bytes.get(self.cursor..end).with_context(|| format!("Truncated KFM at byte {}", self.cursor))?;
        self.cursor = end;
        Ok(value)
    }

    fn u32(&mut self) -> Result<u32> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into()?))
    }

    fn i32(&mut self) -> Result<i32> {
        Ok(i32::from_le_bytes(self.take(4)?.try_into()?))
    }

    fn string(&mut self) -> Result<String> {
        let length = usize::try_from(self.u32()?)?;
        let value = self.take(length)?;
        ensure!(value.is_ascii(), "Unsupported non-ASCII KFM string");
        Ok(String::from_utf8(value.to_vec())?)
    }

    fn count(&mut self, minimum_size: usize, reserved: usize) -> Result<usize> {
        let value = self.i32()?;
        ensure!(value >= 0, "Negative KFM record count");
        let count = usize::try_from(value)?;
        ensure!(count <= self.remaining().saturating_sub(reserved) / minimum_size, "Impossible KFM record count");
        Ok(count)
    }
}

/// Decode a complete manifest. Trailing bytes and unsupported variants are errors.
pub fn decode_kfm(bytes: &[u8]) -> Result<KfmManifest> {
    let mut input = Reader { bytes, cursor: 0 };
    ensure!(input.take(HEADER.len())? == HEADER, "Unsupported KFM header/version");
    let unknown_byte = input.take(1)?[0];
    ensure!(unknown_byte == 1, "Unsupported KFM prefix byte {unknown_byte}");
    let nif_file_name = input.string()?;
    let master = input.string()?;
    let unknown_int_1 = input.i32()?;
    let unknown_int_2 = input.i32()?;
    let unknown_float_1 = Float32 { bits: input.u32()? };
    let unknown_float_2 = Float32 { bits: input.u32()? };
    // An animation has four scalar/length fields even when its filename is empty.
    // The trailing opaque integer needs four bytes of its own.
    let count = input.count(16, 4)?;
    let mut animations = Vec::with_capacity(count);
    for index in 0..count {
        let animation = (|| -> Result<Animation> {
            let event_code = input.i32()?;
            let kf_file_name = input.string()?;
            let sequence_index = input.i32()?;
            let transition_count = input.count(8, 4)?;
            let mut transitions = Vec::with_capacity(transition_count);
            for _ in 0..transition_count {
                let animation = input.i32()?;
                let transition_type = input.i32()?;
                ensure!(transition_type == 5, "Unsupported KFM transition type {transition_type}");
                transitions.push(Transition { animation, transition_type });
            }
            Ok(Animation { event_code, kf_file_name, index: sequence_index, transitions })
        })()
        .with_context(|| format!("KFM animation {index}"))?;
        animations.push(animation);
    }
    let unknown_int_3 = input.i32()?;
    ensure!(input.remaining() == 0, "Trailing KFM bytes");
    Ok(KfmManifest {
        unknown_byte,
        nif_file_name,
        master,
        unknown_int_1,
        unknown_int_2,
        unknown_float_1,
        unknown_float_2,
        animations,
        unknown_int_3,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    // Synthetic manifest, fixed byte fixture: one event, one type-5 transition.
    const FIXTURE: &[u8] = b";Gamebryo KFM File Version 2.0.0.0b\n\x01\x08\0\0\0test.nif\x04\0\0\0root\x01\0\0\0\x02\0\0\0\0\0\0\x80\xcd\xcc\xcc\x3d\x01\0\0\0\xe8\x03\0\0\x07\0\0\0idle.kf\0\0\0\0\x01\0\0\0\xe9\x03\0\0\x05\0\0\0\0\0\0\0";

    #[test]
    fn manifest_preserves_opaque_bits_and_ordered_references() {
        let manifest = decode_kfm(FIXTURE).unwrap();
        assert_eq!(manifest.nif_file_name, "test.nif");
        assert_eq!(manifest.master, "root");
        assert_eq!(manifest.unknown_int_2, 2);
        assert_eq!(manifest.unknown_float_1.bits, 0x8000_0000);
        assert!(manifest.unknown_float_1.value().is_sign_negative());
        assert_eq!(manifest.unknown_float_2.bits, 0x3dcc_cccd);
        assert_eq!(manifest.animations[0].event_code, 1000);
        assert_eq!(manifest.animations[0].kf_file_name, "idle.kf");
        assert_eq!(manifest.animations[0].transitions[0].animation, 1001);
    }

    #[test]
    fn no_truncated_prefix_or_trailing_payload_is_accepted() {
        for length in 0..FIXTURE.len() {
            assert!(decode_kfm(&FIXTURE[..length]).is_err(), "prefix {length}");
        }
        let mut bytes = FIXTURE.to_vec();
        bytes.push(0);
        assert!(decode_kfm(&bytes).is_err());
    }

    #[test]
    fn unsupported_variants_and_impossible_counts_fail_before_allocation() {
        let count_offset = HEADER.len() + 1 + 12 + 8 + 16;
        for value in [i32::MAX, -1] {
            let mut bytes = FIXTURE.to_vec();
            bytes[count_offset..count_offset + 4].copy_from_slice(&value.to_le_bytes());
            assert!(decode_kfm(&bytes).is_err());
        }
        let mut bytes = FIXTURE.to_vec();
        bytes[HEADER.len() + 1..HEADER.len() + 5].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(decode_kfm(&bytes).is_err());
        let mut bytes = FIXTURE.to_vec();
        bytes[HEADER.len()] = 0;
        assert!(decode_kfm(&bytes).is_err());
        let mut bytes = FIXTURE.to_vec();
        let type_offset = bytes.len() - 8;
        bytes[type_offset..type_offset + 4].copy_from_slice(&4_i32.to_le_bytes());
        assert!(decode_kfm(&bytes).unwrap_err().to_string().contains("animation"));
    }
}
