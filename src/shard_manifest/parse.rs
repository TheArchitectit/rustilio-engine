use super::*;

pub(super) fn parse_scalar<'a>(line: Option<&'a str>, key: &str) -> Result<&'a str> {
    let line = line.ok_or_else(|| invalid(&format!("missing `{key}` line")))?;
    let mut fields = line.split(' ');
    let name = fields.next().expect("split yields one field");
    let value = fields.next();
    if fields.next().is_some() {
        return Err(invalid(&format!(
            "`{key}` line must have exactly two fields"
        )));
    }
    if name != key {
        return Err(invalid(&format!("expected `{key}` but found `{name}`")));
    }
    let value = value.ok_or_else(|| invalid(&format!("`{key}` line has no value")))?;
    if value.is_empty() {
        return Err(invalid(&format!("`{key}` line has an empty value")));
    }
    Ok(value)
}

pub(super) fn parse_dimension(line: Option<&str>, key: &str) -> Result<usize> {
    let value = parse_scalar(line, key)?;
    let parsed = parse_count(value).ok_or_else(|| {
        invalid(&format!(
            "`{key}` must be canonical decimal digits: `{value}`"
        ))
    })?;
    if parsed == 0 {
        return Err(invalid(&format!("`{key}` must be nonzero")));
    }
    if parsed > i32::MAX as usize {
        return Err(invalid(&format!(
            "`{key}` exceeds the engine's index limit"
        )));
    }
    Ok(parsed)
}

pub(super) fn validate_target(target: &str) -> Result<()> {
    if target.is_empty() || target.len() > MAX_TARGET {
        return Err(invalid("target must be 1..=64 characters"));
    }
    if !target.bytes().all(|byte| {
        byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'-' | b'.')
    }) {
        return Err(invalid(
            "target must be lowercase ASCII letters, digits, `-` or `.`",
        ));
    }
    Ok(())
}

/// Canonical unsigned decimal: digits only, no sign, no separator, no leading
/// zero (so `to_text` and `parse` are exact inverses).
pub(super) fn parse_count(value: &str) -> Option<usize> {
    if value.is_empty() || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    if value.len() > 1 && value.starts_with('0') {
        return None;
    }
    value.parse().ok()
}

pub(super) fn parse_shard(
    line: &str,
    position: usize,
    hidden: usize,
    codec: Codec,
) -> Result<Entry> {
    let fields: Vec<&str> = line.split(' ').collect();
    if fields.first() != Some(&"shard") {
        return Err(invalid(&format!(
            "expected only `shard` lines after `codec`, found `{}`",
            fields.first().copied().unwrap_or("")
        )));
    }
    if fields.len() != 6 {
        return Err(invalid(
            "a shard line is `shard <index> <start> <end> <bytes> <digest>`",
        ));
    }
    let mut counts = [0usize; 4];
    for (slot, text) in counts.iter_mut().zip(&fields[1..5]) {
        *slot = parse_count(text)
            .ok_or_else(|| invalid(&format!("shard field `{text}` is not canonical decimal")))?;
    }
    let [index, start, end, bytes] = counts;
    if index != position {
        return Err(invalid(&format!(
            "shard {index} is out of order; index {position} was expected here"
        )));
    }
    if start >= end {
        return Err(invalid(&format!("shard {index} range must be non-empty")));
    }
    if !start.is_multiple_of(BANK) || !end.is_multiple_of(BANK) {
        return Err(invalid(&format!(
            "shard {index} boundaries must be whole banks"
        )));
    }
    let derived = codec
        .encoded_bytes(hidden, start, end)
        .ok_or_else(|| invalid(&format!("shard {index} is not a whole number of blocks")))?;
    if bytes != derived {
        return Err(invalid(&format!(
            "shard {index} declares {bytes} bytes but the codec derives {derived}"
        )));
    }
    let (algorithm, hex) = fields[5]
        .split_once(':')
        .ok_or_else(|| invalid("shard digest must be `<algorithm>:<hex>`"))?;
    if algorithm != DIGEST_ALGORITHM {
        return Err(invalid(&format!(
            "shard {index} uses digest algorithm `{algorithm}`; this loader verifies only `{DIGEST_ALGORITHM}` and refuses to load an unverified shard"
        )));
    }
    let digest =
        parse_hex16(hex).ok_or_else(|| invalid("shard digest must be 16 lowercase hex digits"))?;
    Ok(Entry {
        index,
        start,
        end,
        bytes,
        digest,
    })
}

pub(super) fn parse_hex16(text: &str) -> Option<u64> {
    if text.len() != 16 {
        return None;
    }
    let mut value = 0u64;
    for byte in text.bytes() {
        let digit = match byte {
            b'0'..=b'9' => u64::from(byte - b'0'),
            b'a'..=b'f' => u64::from(byte - b'a') + 10,
            _ => return None,
        };
        value = (value << 4) | digit;
    }
    Some(value)
}
