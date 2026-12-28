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

/// Canonical unsigned decimal: digits only, no sign, no separator, no leading
/// zero, so `to_text` and `parse` are exact inverses.
pub(super) fn parse_count(value: &str) -> Option<usize> {
    if value.is_empty() || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    if value.len() > 1 && value.starts_with('0') {
        return None;
    }
    value.parse().ok()
}

pub(super) fn is_pinned_revision(value: &str) -> bool {
    value.len() == 40
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}
