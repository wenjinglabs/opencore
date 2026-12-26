//! Object-oriented JSON and common JSON5 syntax. Strings and arrays are
//! traversed for syntax, but only explicit enum strings can become settings.
use super::{key, record, Error, Fields, Result, Value, MAX_DEPTH};
use std::collections::BTreeSet;

pub(super) fn parse(text: &str, fields: Fields) -> Result<Fields> {
    let mut reader = Reader {
        text,
        pos: 0,
        fields,
    };
    reader.skip()?;
    reader.object("", 0, true)?;
    reader.skip()?;
    if reader.pos != text.len() {
        return Err(Error::Format);
    }
    Ok(reader.fields)
}

struct Reader<'a> {
    text: &'a str,
    pos: usize,
    fields: Fields,
}

impl<'a> Reader<'a> {
    fn peek(&self) -> Option<u8> {
        self.text.as_bytes().get(self.pos).copied()
    }
    fn eat(&mut self, ch: u8) -> bool {
        if self.peek() == Some(ch) {
            self.pos += 1;
            true
        } else {
            false
        }
    }
    fn expect(&mut self, ch: u8) -> Result<()> {
        if self.eat(ch) {
            Ok(())
        } else {
            Err(Error::Format)
        }
    }
    fn skip(&mut self) -> Result<&'a str> {
        let start = self.pos;
        loop {
            while self.peek().is_some_and(|ch| ch.is_ascii_whitespace()) {
                self.pos += 1;
            }
            let tail = &self.text[self.pos..];
            if tail.starts_with("//") {
                self.pos += tail.find(['\n', '\r']).unwrap_or(tail.len());
            } else if let Some(after) = tail.strip_prefix("/*") {
                self.pos += 4 + after.find("*/").ok_or(Error::Format)?;
            } else {
                break;
            }
        }
        Ok(&self.text[start..self.pos])
    }
    fn string(&mut self) -> Result<String> {
        let start = self.pos;
        let quote = self.peek().ok_or(Error::Format)?;
        self.pos += 1;
        let mut escaped = false;
        while let Some(ch) = self.peek() {
            self.pos += 1;
            if ch < 32 {
                return Err(Error::Format);
            }
            if escaped {
                escaped = false;
                continue;
            }
            if ch == b'\\' {
                escaped = true;
                continue;
            }
            if ch != quote {
                continue;
            }
            let token = &self.text[start..self.pos];
            if quote == b'"' {
                return serde_json::from_str(token).map_err(|_| Error::Format);
            }
            // Decode single-quoted text through the same escape validator.
            let mut json = String::from("\"");
            let mut chars = token[1..token.len() - 1].chars();
            while let Some(c) = chars.next() {
                match c {
                    '\\' => {
                        let escaped = chars.next().ok_or(Error::Format)?;
                        if escaped != '\'' {
                            json.push('\\');
                        }
                        json.push(escaped);
                    }
                    '"' => json.push_str("\\\""),
                    _ => json.push(c),
                }
            }
            json.push('"');
            return serde_json::from_str(&json).map_err(|_| Error::Format);
        }
        Err(Error::Format)
    }

    fn name(&mut self) -> Result<String> {
        if matches!(self.peek(), Some(b'"' | b'\'')) {
            return self.string();
        }
        let start = self.pos;
        while let Some(ch) = self.peek() {
            if ch.is_ascii_alphabetic()
                || ch == b'_'
                || ch == b'$'
                || (self.pos > start && ch.is_ascii_digit())
            {
                self.pos += 1;
            } else {
                break;
            }
        }
        if start == self.pos {
            return Err(Error::Format);
        }
        Ok(self.text[start..self.pos].to_owned())
    }

    fn object(&mut self, path: &str, depth: usize, editable: bool) -> Result<()> {
        self.expect(b'{')?;
        let mut seen = BTreeSet::new();
        loop {
            let comments = self.skip()?;
            if self.eat(b'}') {
                break;
            }
            let name = self.name()?;
            let child = key(path, &name)?;
            if !seen.insert(name) {
                return Err(Error::Format);
            }
            self.skip()?;
            self.expect(b':')?;
            self.skip()?;
            self.value(child, depth + 1, editable, comments)?;
            self.skip()?;
            if self.eat(b'}') {
                break;
            }
            self.expect(b',')?;
        }
        Ok(())
    }

    fn value(&mut self, path: String, depth: usize, editable: bool, comments: &str) -> Result<()> {
        if depth > MAX_DEPTH {
            return Err(Error::Limit);
        }
        let start = self.pos;
        let v = match self.peek() {
            Some(b'{') => return self.object(&path, depth, editable),
            Some(b'[') => {
                self.pos += 1;
                loop {
                    self.skip()?;
                    if self.eat(b']') {
                        break;
                    }
                    self.value(String::new(), depth + 1, false, "")?;
                    self.skip()?;
                    if self.eat(b']') {
                        break;
                    }
                    self.expect(b',')?;
                }
                return Ok(());
            }
            Some(b'\'' | b'"') => Value::String(self.string()?),
            _ => {
                while let Some(ch) = self.peek() {
                    if ch.is_ascii_whitespace() || matches!(ch, b',' | b'}' | b']' | b'/') {
                        break;
                    }
                    self.pos += 1;
                }
                let token = &self.text[start..self.pos];
                match token {
                    "true" => Value::Bool(true),
                    "false" => Value::Bool(false),
                    "null" | "Infinity" | "-Infinity" | "+Infinity" | "NaN" => Value::Null,
                    _ => numeric(token)?,
                }
            }
        };
        if editable {
            record(&mut self.fields, path, v, start..self.pos, comments)?;
        }
        Ok(())
    }
}

fn numeric(token: &str) -> Result<Value> {
    let number = token.strip_prefix('+').unwrap_or(token);
    if let Some(hex) = number
        .strip_prefix("0x")
        .or_else(|| number.strip_prefix("0X"))
    {
        return i64::from_str_radix(hex, 16)
            .map(Value::from)
            .map_err(|_| Error::Format);
    }
    if !number.contains(['.', 'e', 'E']) {
        return number
            .parse::<i64>()
            .map(Value::from)
            .map_err(|_| Error::Format);
    }
    number
        .parse::<f64>()
        .ok()
        .filter(|x| x.is_finite())
        .map(Value::from)
        .ok_or(Error::Format)
}
