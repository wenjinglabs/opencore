use super::{key, record, Error, Fields, Result, Value, MAX_DEPTH};
use std::collections::BTreeSet;

// Forge-style TOML comments and simple properties files put help and ranges
// on the contiguous comment lines preceding an option.
fn comments(text: &str, offset: usize) -> &str {
    let end = text[..offset].rfind('\n').map_or(0, |p| p + 1);
    let mut start = end;
    for line in text[..end].split_inclusive('\n').rev().take(12) {
        if !line.trim_start().starts_with(['#', '!']) {
            break;
        }
        start -= line.len();
    }
    &text[start..end]
}

pub(super) fn toml(text: &str) -> Result<Fields> {
    let document = toml_edit::ImDocument::parse(text).map_err(|_| Error::Format)?;
    let mut fields = Fields::new();
    table(text, document.as_table(), "", 0, &mut fields)?;
    Ok(fields)
}

fn table(
    text: &str,
    items: &dyn toml_edit::TableLike,
    parent: &str,
    depth: usize,
    fields: &mut Fields,
) -> Result<()> {
    if depth > MAX_DEPTH {
        return Err(Error::Limit);
    }
    for (name, item) in items.iter() {
        let path = key(parent, name)?;
        if let Some(nested) = item.as_table_like() {
            table(text, nested, &path, depth + 1, fields)?;
        } else if let Some(v) = item.as_value() {
            let span = v.span().ok_or(Error::Format)?;
            let scalar = if let Some(b) = v.as_bool() {
                Value::Bool(b)
            } else if let Some(i) = v.as_integer() {
                Value::from(i)
            } else if let Some(f) = v.as_float() {
                Value::from(f)
            } else if let Some(s) = v.as_str() {
                Value::from(s)
            } else {
                continue;
            };
            let notes = comments(text, span.start);
            record(fields, path, scalar, span, notes)?;
        }
    }
    Ok(())
}

pub(super) fn properties(text: &str) -> Result<Fields> {
    let mut fields = Fields::new();
    let mut seen = BTreeSet::new();
    let mut offset = 0;
    let mut continued = false;
    for line in text.split_inclusive('\n') {
        let start = offset;
        offset += line.len();
        let raw = line.trim_end_matches(['\r', '\n']);
        if !continued && raw.trim_start().starts_with(['#', '!']) {
            continue;
        }
        let skip = continued;
        continued = raw.bytes().rev().take_while(|&b| b == b'\\').count() % 2 == 1;
        if skip || continued {
            continue;
        }
        let Some((name, rest)) = raw.split_once(['=', ':']) else {
            continue;
        };
        let name = name.trim();
        if name.is_empty() || name.contains('\\') || name.contains(char::is_whitespace) {
            continue;
        }
        if !seen.insert(name) {
            return Err(Error::Format);
        }
        let literal = rest.trim();
        if literal.is_empty() {
            continue;
        }
        let pos = start + raw.len() - rest.trim_start().len();
        let value = match literal {
            "true" => Value::Bool(true),
            "false" => Value::Bool(false),
            _ => literal
                .parse::<i64>()
                .ok()
                .map(Value::from)
                .or_else(|| literal.parse::<f64>().ok().map(Value::from))
                .unwrap_or_else(|| Value::String(literal.to_owned())),
        };
        record(
            &mut fields,
            key("", name)?,
            value,
            pos..pos + literal.len(),
            comments(text, start),
        )?;
    }
    Ok(fields)
}
