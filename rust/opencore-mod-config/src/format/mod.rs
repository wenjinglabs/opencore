//! Locate editable spans without re-serializing the surrounding configuration.
mod json;
mod lines;

use crate::{Error, Result};
use serde::Serialize;
use serde_json::Value;
use std::{collections::BTreeMap, ops::Range};

type Fields = BTreeMap<String, Field>;
const MAX_DEPTH: usize = 32;
const MAX_FIELDS: usize = 4096;

#[derive(Debug, Serialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Kind {
    Boolean,
    Integer,
    Decimal,
    Choice,
}

#[derive(Debug, Serialize)]
pub struct Field {
    /// RFC 6901 pointer into an object or TOML table.
    pub key: String,
    pub kind: Kind,
    pub value: Value,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub choices: Vec<String>,
    pub description: String,
    #[serde(skip)]
    pub(crate) span: Range<usize>,
}

impl Field {
    pub(crate) fn equals(&self, v: &Value) -> bool {
        self.value == *v || (self.kind == Kind::Decimal && self.value.as_f64() == v.as_f64())
    }
    pub(crate) fn encode(&self, v: &Value, properties: bool) -> Result<String> {
        match self.kind {
            Kind::Boolean if v.is_boolean() => Ok(v.to_string()),
            Kind::Choice
                if v.as_str()
                    .is_some_and(|s| self.choices.iter().any(|c| c == s)) =>
            {
                if properties {
                    Ok(v.as_str().unwrap().to_owned())
                } else {
                    Ok(v.to_string())
                }
            }
            Kind::Integer | Kind::Decimal => {
                let number = v.as_f64().filter(|x| x.is_finite()).ok_or(Error::Value)?;
                if self.min.is_some_and(|min| number < min)
                    || self.max.is_some_and(|max| number > max)
                {
                    return Err(Error::Value);
                }
                if self.kind == Kind::Integer {
                    safe_integer(v).map(|i| i.to_string()).ok_or(Error::Value)
                } else {
                    Ok(Value::from(number).to_string())
                }
            }
            _ => Err(Error::Value),
        }
    }
}

fn safe_integer(value: &Value) -> Option<i64> {
    // Must round-trip through a JSON client without losing precision.
    value
        .as_i64()
        .filter(|v| v.unsigned_abs() <= 9_007_199_254_740_991)
}

fn key(parent: &str, name: &str) -> Result<String> {
    if name.is_empty() || name.chars().any(char::is_control) || name.len() > 256 {
        return Err(Error::Format);
    }
    let path = format!("{parent}/{}", name.replace('~', "~0").replace('/', "~1"));
    if path.len() > 768 {
        return Err(Error::Limit);
    }
    Ok(path)
}

fn option(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
}

fn number(s: &str) -> Option<f64> {
    s.trim().parse::<f64>().ok().filter(|n| n.is_finite())
}

#[derive(Default)]
struct Hints {
    min: Option<f64>,
    max: Option<f64>,
    choices: Vec<String>,
    description: String,
}
impl Hints {
    fn parse(notes: &str) -> Self {
        let mut h = Self::default();
        for raw in notes.lines() {
            let line = raw
                .trim()
                .trim_start_matches(['#', '/', '*'])
                .trim()
                .trim_end_matches("*/")
                .trim();
            let lower = line.to_ascii_lowercase();
            if let Some((lo, hi)) = lower.strip_prefix("range:").and_then(|r| r.split_once('~')) {
                h.min = number(lo);
                h.max = number(hi);
            } else if lower.starts_with("min:") || lower.starts_with("max:") {
                for part in lower.split(',').map(str::trim) {
                    if let Some(n) = part.strip_prefix("min:") {
                        h.min = number(n);
                    }
                    if let Some(n) = part.strip_prefix("max:") {
                        h.max = number(n);
                    }
                }
            } else if lower.starts_with("allowed values:") || lower.starts_with("allowed:") {
                let values: Vec<_> = line
                    .split_once(':')
                    .unwrap()
                    .1
                    .split(',')
                    .map(str::trim)
                    .collect();
                if !values.is_empty() && values.len() <= 48 && values.iter().all(|x| option(x)) {
                    h.choices = values.into_iter().map(str::to_owned).collect();
                }
            } else if !line.is_empty() && h.description.len() < 384 {
                if !h.description.is_empty() {
                    h.description.push(' ');
                }
                h.description
                    .extend(line.chars().filter(|c| !c.is_control()).take(192));
            }
        }
        h
    }
}

fn record(
    fields: &mut Fields,
    key: String,
    value: Value,
    span: Range<usize>,
    comments: &str,
) -> Result<()> {
    // Never expose arbitrary strings, credentials, command arguments, arrays or nulls.
    let normalized = key.to_ascii_lowercase().replace(['_', '-'], "");
    if [
        "password",
        "secret",
        "token",
        "apikey",
        "credential",
        "privatekey",
        "webhook",
        "accesskey",
    ]
    .iter()
    .any(|s| normalized.contains(s))
    {
        return Ok(());
    }
    let mut h = Hints::parse(comments);
    let kind = match &value {
        Value::Bool(_) => Kind::Boolean,
        Value::Number(n) if n.is_f64() => Kind::Decimal,
        Value::Number(_) if safe_integer(&value).is_some() => Kind::Integer,
        Value::String(s) if h.choices.contains(s) => Kind::Choice,
        _ => return Ok(()),
    };
    if !matches!(kind, Kind::Integer | Kind::Decimal) {
        h.min = None;
        h.max = None;
    }
    if kind != Kind::Choice {
        h.choices.clear();
    }
    if h.min.zip(h.max).is_some_and(|(lo, hi)| lo > hi) {
        return Err(Error::Format);
    }
    if fields.len() >= MAX_FIELDS {
        return Err(Error::Limit);
    }
    let field = Field {
        key: key.clone(),
        kind,
        value,
        min: h.min,
        max: h.max,
        choices: h.choices,
        description: h.description,
        span,
    };
    if fields.insert(key, field).is_some() {
        return Err(Error::Format);
    }
    Ok(())
}

pub(super) fn parse(file: &str, text: &str) -> Result<Fields> {
    let raw = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut fields = match file.rsplit_once('.').map(|(_, e)| e) {
        Some("json") => {
            serde_json::from_str::<Value>(raw).map_err(|_| Error::Format)?;
            json::parse(raw)?
        }
        Some("json5") => json::parse(raw)?,
        Some("toml") => lines::toml(raw)?,
        Some("properties") => lines::properties(raw)?,
        _ => return Err(Error::Path),
    };
    let offset = text.len() - raw.len();
    if offset != 0 {
        for f in fields.values_mut() {
            f.span.start += offset;
            f.span.end += offset;
        }
    }
    Ok(fields)
}
