//! The oracle's own reader of the GGUF metadata.
//!
//! The shared container reader keeps only the element type and the element
//! count of an array, and the model needs the contents of two integer arrays.
//! This reader walks the key-value header of the same held descriptor and
//! returns every scalar and every integer array. An array of another element
//! type is reported by its element type and its count.

use std::collections::BTreeMap;

use crate::artifact::HeldArtifact;

/// One metadata value.
#[derive(Clone, Debug, PartialEq)]
pub enum Meta {
    Bool(bool),
    Unsigned(u64),
    Signed(i64),
    Float(f64),
    Text(String),
    Ints(Vec<i64>),
    Array { element: u32, count: u64 },
}

const GGUF_STRING: u32 = 8;
const GGUF_ARRAY: u32 = 9;
const STRING_LIMIT: u64 = 16 * 1024 * 1024;
const ARRAY_LIMIT: u64 = 1 << 24;
const KEY_LIMIT: u64 = 65_536;

/// The key-value header of the container, by key.
pub fn read(held: &HeldArtifact) -> Result<BTreeMap<String, Meta>, String> {
    let mut cursor = Cursor { held, at: 0 };
    if cursor.bytes(4)? != b"GGUF" {
        return Err("metadata: not a GGUF container".to_string());
    }
    if cursor.u32()? != 3 {
        return Err("metadata: only GGUF version 3 is read".to_string());
    }
    // The count of tensors precedes the count of metadata pairs.
    let _tensors = cursor.u64()?;
    let pairs = cursor.u64()?;
    if pairs > KEY_LIMIT {
        return Err(format!("metadata: {pairs} pairs is more than {KEY_LIMIT}"));
    }
    let mut meta = BTreeMap::new();
    for _ in 0..pairs {
        let key = cursor.string(KEY_LIMIT, "a key")?;
        let value = cursor.value(&key)?;
        if meta.insert(key.clone(), value).is_some() {
            return Err(format!("metadata: the key {key} appears twice"));
        }
    }
    Ok(meta)
}

struct Cursor<'a> {
    held: &'a HeldArtifact,
    at: u64,
}

/// The element type codes of GGUF.
const U8: u32 = 0;
const I8: u32 = 1;
const U16: u32 = 2;
const I16: u32 = 3;
const U32: u32 = 4;
const I32: u32 = 5;
const F32: u32 = 6;
const BOOL: u32 = 7;
const U64: u32 = 10;
const I64: u32 = 11;
const F64: u32 = 12;

/// The stored width in bytes of a fixed-size GGUF type.
fn width(kind: u32) -> Option<u64> {
    match kind {
        U8 | I8 | BOOL => Some(1),
        U16 | I16 => Some(2),
        U32 | I32 | F32 => Some(4),
        U64 | I64 | F64 => Some(8),
        _ => None,
    }
}

impl Cursor<'_> {
    fn bytes(&mut self, len: u64) -> Result<Vec<u8>, String> {
        let len = usize::try_from(len).map_err(|_| "metadata: a length overflows".to_string())?;
        let mut buffer = vec![0_u8; len];
        self.held
            .read_at(self.at, &mut buffer)
            .map_err(|failure| format!("metadata: read at byte {}: {failure}", self.at))?;
        self.at += len as u64;
        Ok(buffer)
    }

    fn skip(&mut self, len: u64) -> Result<(), String> {
        self.at = self
            .at
            .checked_add(len)
            .ok_or_else(|| "metadata: an offset overflows".to_string())?;
        if self.at > self.held.identity().len {
            return Err("metadata: the header runs past the end of the file".to_string());
        }
        Ok(())
    }

    fn u32(&mut self) -> Result<u32, String> {
        let bytes = self.bytes(4)?;
        Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    fn u64(&mut self) -> Result<u64, String> {
        let bytes = self.bytes(8)?;
        let mut out = [0_u8; 8];
        out.copy_from_slice(&bytes);
        Ok(u64::from_le_bytes(out))
    }

    fn string(&mut self, limit: u64, what: &str) -> Result<String, String> {
        let len = self.u64()?;
        if len > limit {
            return Err(format!(
                "metadata: {what} of {len} bytes is longer than {limit}"
            ));
        }
        let bytes = self.bytes(len)?;
        String::from_utf8(bytes).map_err(|_| format!("metadata: {what} is not UTF-8"))
    }

    fn value(&mut self, key: &str) -> Result<Meta, String> {
        let kind = self.u32()?;
        match kind {
            GGUF_STRING => Ok(Meta::Text(self.string(STRING_LIMIT, key)?)),
            GGUF_ARRAY => self.array(key),
            _ if width(kind).is_some() => self.scalar(kind),
            _ => Err(format!(
                "metadata: the key {key} has value type {kind}, which is not a GGUF type"
            )),
        }
    }

    /// One scalar of a fixed-size type.
    fn scalar(&mut self, kind: u32) -> Result<Meta, String> {
        let stored =
            width(kind).ok_or_else(|| format!("metadata: value type {kind} is not a GGUF type"))?;
        let bytes = self.bytes(stored)?;
        // The value in the low bytes, sign-extended from the stored width.
        let widen = |signed: bool| {
            let mut out = 0_u64;
            for (index, &byte) in bytes.iter().enumerate() {
                out |= u64::from(byte) << (8 * index);
            }
            let unused = 64 - 8 * bytes.len();
            if signed {
                (out << unused) as i64 >> unused
            } else {
                out as i64
            }
        };

        Ok(match kind {
            U8 | U16 | U32 | U64 => Meta::Unsigned(widen(false) as u64),
            I8 | I16 | I32 | I64 => Meta::Signed(widen(true)),
            BOOL => Meta::Bool(bytes[0] != 0),
            F32 => Meta::Float(f64::from(f32::from_le_bytes([
                bytes[0], bytes[1], bytes[2], bytes[3],
            ]))),
            F64 => {
                let mut eight = [0_u8; 8];
                eight.copy_from_slice(&bytes);
                Meta::Float(f64::from_le_bytes(eight))
            }
            _ => {
                return Err(format!(
                    "metadata: value type {kind} is not a fixed-size GGUF type"
                ));
            }
        })
    }

    fn array(&mut self, key: &str) -> Result<Meta, String> {
        let element = self.u32()?;
        let count = self.u64()?;
        let Some(element_width) = width(element) else {
            if element == GGUF_STRING {
                return self.string_array(count, key);
            }
            return Err(format!(
                "metadata: the array {key} has element type {element}, \
                 which is not a GGUF type or a string"
            ));
        };
        if count > ARRAY_LIMIT {
            return Err(format!(
                "metadata: the array {key} of {count} elements is longer than {ARRAY_LIMIT}"
            ));
        }
        let bytes = count
            .checked_mul(element_width)
            .ok_or_else(|| "metadata: an array length overflows".to_string())?;
        if !matches!(element, I8 | I16 | I32 | I64) {
            self.skip(bytes)?;
            return Ok(Meta::Array { element, count });
        }
        let mut values = Vec::with_capacity(count as usize);
        for _ in 0..count {
            values.push(match self.scalar(element)? {
                Meta::Signed(value) => value,
                _ => return Err(format!("metadata: the array {key} is not read as integers")),
            });
        }
        Ok(Meta::Ints(values))
    }

    fn string_array(&mut self, count: u64, key: &str) -> Result<Meta, String> {
        if count > ARRAY_LIMIT {
            return Err(format!(
                "metadata: the array {key} of {count} elements is longer than {ARRAY_LIMIT}"
            ));
        }
        for _ in 0..count {
            self.string(STRING_LIMIT, key)?;
        }
        Ok(Meta::Array {
            element: GGUF_STRING,
            count,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::quant_codecs::f16_to_f32;

    /// A GGUF v3 header with no tensor, assembled from the format.
    fn header(bad: bool) -> Vec<u8> {
        let mut out = b"GGUF".to_vec();
        out.extend_from_slice(&3_u32.to_le_bytes());
        out.extend_from_slice(&0_u64.to_le_bytes());
        let mut pairs: Vec<u8> = Vec::new();
        let pairs_count: u64 = if bad { 13 } else { 12 };
        let mut pair = |key: &str, kind: u32, value: &[u8]| {
            pairs.extend_from_slice(&(key.len() as u64).to_le_bytes());
            pairs.extend_from_slice(key.as_bytes());
            pairs.extend_from_slice(&kind.to_le_bytes());
            pairs.extend_from_slice(value);
        };
        pair("a.uint", U32, &7_u32.to_le_bytes());
        pair("a.small", I8, &(-3_i8).to_le_bytes());
        pair("a.byte", U8, &[200]);
        pair("a.flag", BOOL, &[1]);
        pair("a.single", F32, &0.5_f32.to_le_bytes());
        pair("a.double", F64, &0.25_f64.to_le_bytes());
        pair(
            "a.text",
            GGUF_STRING,
            b"\x04\x00\x00\x00\x00\x00\x00\x00name",
        );
        pair("a.wide", U64, &(1_u64 << 40).to_le_bytes());
        pair("a.negative", I16, &(-2_i16).to_le_bytes());
        let mut ints = I32.to_le_bytes().to_vec();
        ints.extend_from_slice(&3_u64.to_le_bytes());
        ints.extend_from_slice(&16_i32.to_le_bytes());
        ints.extend_from_slice(&(-4_i32).to_le_bytes());
        ints.extend_from_slice(&0_i32.to_le_bytes());
        pair("a.ints", GGUF_ARRAY, &ints);
        let mut floats = F32.to_le_bytes().to_vec();
        floats.extend_from_slice(&2_u64.to_le_bytes());
        floats.extend_from_slice(&[0; 8]);
        pair("a.floats", GGUF_ARRAY, &floats);
        let mut strings = GGUF_STRING.to_le_bytes().to_vec();
        strings.extend_from_slice(&1_u64.to_le_bytes());
        strings.extend_from_slice(&1_u64.to_le_bytes());
        strings.push(b'x');
        pair("a.strings", GGUF_ARRAY, &strings);
        if bad {
            pair("a.bad", 99, &[]);
        }
        out.extend_from_slice(&(pairs_count).to_le_bytes());
        out.extend_from_slice(&pairs);
        out
    }

    #[test]
    fn the_header_reader_returns_scalars_and_integer_arrays() {
        let file = tempfile::NamedTempFile::new().expect("a temporary file");
        std::fs::write(file.path(), header(false)).expect("the header is written");
        let held = HeldArtifact::open(file.path()).expect("the file is held");
        let meta = read(&held).expect("the header is read");
        assert_eq!(meta.len(), 12);
        assert_eq!(meta["a.uint"], Meta::Unsigned(7));
        assert_eq!(meta["a.small"], Meta::Signed(-3));
        assert_eq!(meta["a.byte"], Meta::Unsigned(200));
        assert_eq!(meta["a.flag"], Meta::Bool(true));
        assert_eq!(meta["a.single"], Meta::Float(0.5));
        assert_eq!(meta["a.double"], Meta::Float(0.25));
        assert_eq!(meta["a.text"], Meta::Text("name".to_string()));
        assert_eq!(meta["a.wide"], Meta::Unsigned(1 << 40));
        assert_eq!(meta["a.negative"], Meta::Signed(-2));
        assert_eq!(meta["a.ints"], Meta::Ints(vec![16, -4, 0]));
        assert_eq!(
            meta["a.floats"],
            Meta::Array {
                element: F32,
                count: 2
            }
        );
        assert_eq!(
            meta["a.strings"],
            Meta::Array {
                element: GGUF_STRING,
                count: 1
            }
        );
        std::fs::write(file.path(), header(true)).expect("the header is written");
        let held_again = HeldArtifact::open(file.path()).expect("the file is held");
        let failure = read(&held_again).expect_err("the value type 99 is refused");
        assert!(failure.contains("a.bad"), "{failure}");
    }

    #[test]
    fn the_shared_f16_conversion_is_exact_at_the_corners() {
        for (bits, value) in [
            (0x0000, 0.0),
            (0x8000, -0.0),
            (0x0001, 2.0_f32.powi(-24)),
            (0x0400, 2.0_f32.powi(-14)),
            (0x3E00, 1.5),
            (0x3555, 0.333251953125),
            (0x7BFF, 65504.0),
        ] {
            assert_eq!(f16_to_f32(bits), value, "bits {bits:#06x}");
        }
        assert_eq!(f16_to_f32(0x7C00), f32::INFINITY);
        assert_eq!(f16_to_f32(0xFC00), f32::NEG_INFINITY);
        assert_eq!(f16_to_f32(0x3555), (1.0 + 341.0 / 1024.0) / 4.0);
    }
}
