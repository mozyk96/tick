//! Parser, formatter, and schema validator for the standalone TKC data format.

use crate::diagnostic::{Diag, Span};
use std::collections::BTreeMap;
use std::fmt::Write;

const MAX_INPUT: usize = 1024 * 1024;
const MAX_NODES: usize = 16_384;
const MAX_DEPTH: usize = 64;
const MAX_EXPANSION: usize = 1024 * 1024;
const MAX_INTERPOLATION_WORK: usize = 4 * 1024 * 1024;
const MAX_VALIDATION_STEPS: usize = MAX_NODES * 4;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Value {
    Object(BTreeMap<String, Value>),
    Array(Vec<Value>),
    String(String),
    Number(String),
    Bool(bool),
    Null,
    /// Number lexeme followed by a unit suffix.
    Unit(String, String),
}

/// Parses one TKC document and resolves its string interpolations.
pub fn parse(source: &str) -> Result<Value, Diag> {
    let value = Parser::document(source, false)?;
    Interpolation {
        root: &value,
        active: Vec::new(),
        expanded: 0,
        work: 0,
    }
    .resolve(&value)
}

/// Formats a value with sorted object keys and two-space indentation.
pub fn serialize(value: &Value) -> String {
    let mut out = String::new();
    write_value(value, 0, &mut out);
    out.push('\n');
    out
}

/// Validates a value against a standalone TKC schema document.
pub fn validate(value: &Value, schema: &str) -> Result<(), Diag> {
    let schema = Parser::document(schema, true)?;
    let mut steps = MAX_VALIDATION_STEPS;
    Rule::compile(schema)?.check(value, &mut Vec::new(), &mut steps)
}

struct Parser<'a> {
    source: &'a str,
    pos: usize,
    nodes: usize,
    schema: bool,
}

impl<'a> Parser<'a> {
    fn document(source: &'a str, schema: bool) -> Result<Value, Diag> {
        if source.len() > MAX_INPUT {
            return Err(Diag::new("TKC_LIMIT", 0..0, "TKC source exceeds 1 MiB"));
        }
        let mut parser = Self {
            source,
            pos: 0,
            nodes: 0,
            schema,
        };
        parser.trivia()?;
        let start = parser.pos;
        let implicit = (parser.peek() == Some(b'"') || parser.peek().is_some_and(is_key_start))
            && parser.key().is_ok()
            && {
                parser.trivia()?;
                matches!(parser.peek(), Some(b':' | b'='))
            };
        parser.pos = start;

        let value = if implicit {
            parser.count(0)?;
            parser.object(0, false)?
        } else {
            parser.value(0)?
        };
        parser.trivia()?;
        if parser.peek().is_some() {
            return Err(parser.error("unexpected content after document"));
        }
        Ok(value)
    }

    fn value(&mut self, depth: usize) -> Result<Value, Diag> {
        self.count(depth)?;
        match self.peek() {
            Some(b'{') => {
                self.pos += 1;
                self.object(depth, true)
            }
            Some(b'[') => {
                self.pos += 1;
                self.array(depth)
            }
            Some(b'"') => self.string().map(Value::String),
            Some(b'-' | b'0'..=b'9') => self.number(),
            Some(byte) if is_key_start(byte) => {
                let start = self.pos;
                self.identifier();
                let name = &self.source[start..self.pos];
                if self.schema {
                    if let Some(b'[') = self.peek() {
                        let Some(end) = self.source[self.pos..].find(']') else {
                            return Err(self.error("unclosed schema range"));
                        };
                        self.pos += end + 1;
                    }
                    return Ok(Value::String(self.source[start..self.pos].to_owned()));
                }
                match name {
                    "true" => Ok(Value::Bool(true)),
                    "false" => Ok(Value::Bool(false)),
                    "null" => Ok(Value::Null),
                    _ => Err(Diag::new("TKC_PARSE", start..self.pos, "unknown literal")),
                }
            }
            _ => Err(self.error("expected a value")),
        }
    }

    fn count(&mut self, depth: usize) -> Result<(), Diag> {
        self.nodes += 1;
        if depth > MAX_DEPTH || self.nodes > MAX_NODES {
            return Err(Diag::new(
                "TKC_LIMIT",
                self.pos..self.pos,
                "TKC nesting or node limit exceeded",
            ));
        }
        Ok(())
    }

    fn object(&mut self, depth: usize, braced: bool) -> Result<Value, Diag> {
        let end = braced.then_some(b'}');
        let mut fields = BTreeMap::new();
        self.trivia()?;
        while self.peek() != end {
            let start = self.pos;
            let key = self.key()?;
            let key_end = self.pos;
            if fields.contains_key(&key) {
                return Err(Diag::new(
                    "TKC_PARSE",
                    start..key_end,
                    format!("duplicate key {key:?}"),
                ));
            }
            self.trivia()?;
            if !matches!(self.peek(), Some(b':' | b'=')) {
                return Err(self.error("expected ':' or '=' after key"));
            }
            self.pos += 1;
            self.trivia()?;
            fields.insert(key, self.value(depth + 1)?);
            self.separator(end)?;
        }
        if braced {
            self.pos += 1;
        }
        Ok(Value::Object(fields))
    }

    fn array(&mut self, depth: usize) -> Result<Value, Diag> {
        let mut items = Vec::new();
        self.trivia()?;
        while self.peek() != Some(b']') {
            items.push(self.value(depth + 1)?);
            self.separator(Some(b']'))?;
        }
        self.pos += 1;
        Ok(Value::Array(items))
    }

    fn separator(&mut self, end: Option<u8>) -> Result<(), Diag> {
        let newline = self.trivia()?;
        if self.peek() == Some(b',') {
            self.pos += 1;
            self.trivia()?;
        } else if self.peek() != end && !newline {
            return Err(self.error("expected a comma, newline, or closing delimiter"));
        }
        Ok(())
    }

    fn key(&mut self) -> Result<String, Diag> {
        if self.peek() == Some(b'"') {
            return self.string();
        }
        if !self.peek().is_some_and(is_key_start) {
            return Err(self.error("expected an object key"));
        }
        let start = self.pos;
        self.identifier();
        if self.schema && self.peek() == Some(b'?') {
            self.pos += 1;
        }
        Ok(self.source[start..self.pos].to_owned())
    }

    fn identifier(&mut self) {
        self.pos += 1;
        while self.peek().is_some_and(is_key_continue) {
            self.pos += 1;
        }
    }

    fn number(&mut self) -> Result<Value, Diag> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        if self.peek() == Some(b'0') {
            self.pos += 1;
            if matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(self.error("leading zero in number"));
            }
        } else {
            self.digits()?;
        }
        if self.peek() == Some(b'.') {
            self.pos += 1;
            self.digits()?;
        }
        if matches!(self.peek(), Some(b'e' | b'E'))
            && matches!(
                self.source.as_bytes().get(self.pos + 1),
                Some(b'+' | b'-' | b'0'..=b'9')
            )
        {
            self.pos += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            self.digits()?;
        }
        let number = self.source[start..self.pos].to_owned();
        let unit_start = self.pos;
        match self.peek() {
            Some(b'%') => self.pos += 1,
            Some(b'a'..=b'z' | b'A'..=b'Z') => {
                self.pos += 1;
                while matches!(
                    self.peek(),
                    Some(b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'_')
                ) {
                    self.pos += 1;
                }
            }
            _ => return Ok(Value::Number(number)),
        }
        Ok(Value::Unit(
            number,
            self.source[unit_start..self.pos].to_owned(),
        ))
    }

    fn digits(&mut self) -> Result<(), Diag> {
        let start = self.pos;
        while matches!(self.peek(), Some(b'0'..=b'9')) {
            self.pos += 1;
        }
        if self.pos == start {
            return Err(self.error("expected a digit"));
        }
        Ok(())
    }

    fn string(&mut self) -> Result<String, Diag> {
        self.pos += 1;
        let mut text = String::new();
        while let Some(ch) = self.source[self.pos..].chars().next() {
            match ch {
                '"' => {
                    self.pos += 1;
                    return Ok(text);
                }
                '\\' => {
                    self.pos += 1;
                    let escaped = match self.peek() {
                        Some(b'"') => '"',
                        Some(b'\\') => '\\',
                        Some(b'/') => '/',
                        Some(b'b') => '\u{8}',
                        Some(b'f') => '\u{c}',
                        Some(b'n') => '\n',
                        Some(b'r') => '\r',
                        Some(b't') => '\t',
                        Some(b'u') => {
                            self.pos += 1;
                            text.push(self.unicode_escape()?);
                            continue;
                        }
                        _ => return Err(self.error("invalid string escape")),
                    };
                    self.pos += 1;
                    text.push(escaped);
                }
                '\u{0}'..='\u{1f}' => return Err(self.error("unescaped control character")),
                _ => {
                    self.pos += ch.len_utf8();
                    text.push(ch);
                }
            }
        }
        Err(self.error("unclosed string"))
    }

    fn unicode_escape(&mut self) -> Result<char, Diag> {
        let start = self.pos;
        let first = self.hex_quad()?;
        let code =
            if (0xd800..=0xdbff).contains(&first) && self.source[self.pos..].starts_with("\\u") {
                self.pos += 2;
                let second = self.hex_quad()?;
                if !(0xdc00..=0xdfff).contains(&second) {
                    return Err(Diag::new(
                        "TKC_PARSE",
                        start..self.pos,
                        "invalid Unicode surrogate pair",
                    ));
                }
                0x10000 + ((first - 0xd800) << 10) + (second - 0xdc00)
            } else {
                first
            };
        char::from_u32(code)
            .ok_or_else(|| Diag::new("TKC_PARSE", start..self.pos, "invalid Unicode scalar"))
    }

    fn hex_quad(&mut self) -> Result<u32, Diag> {
        let mut value = 0;
        for _ in 0..4 {
            let Some(digit) = self.peek().and_then(|byte| char::from(byte).to_digit(16)) else {
                return Err(self.error("expected four hexadecimal digits"));
            };
            value = value * 16 + digit;
            self.pos += 1;
        }
        Ok(value)
    }

    fn trivia(&mut self) -> Result<bool, Diag> {
        let mut newline = false;
        loop {
            match self.peek() {
                Some(b' ' | b'\t') => self.pos += 1,
                Some(b'\r' | b'\n') => {
                    self.pos += 1;
                    newline = true;
                }
                Some(b'#') => self.line_comment(),
                Some(b'/') if self.source[self.pos..].starts_with("//") => self.line_comment(),
                Some(b'/') if self.source[self.pos..].starts_with("/*") => {
                    let body = &self.source[self.pos + 2..];
                    let end = body
                        .find("*/")
                        .ok_or_else(|| self.error("unclosed block comment"))?;
                    newline |= body[..end].contains(['\r', '\n']);
                    self.pos += end + 4;
                }
                _ => return Ok(newline),
            }
        }
    }

    fn line_comment(&mut self) {
        let rest = &self.source[self.pos..];
        self.pos += rest.find(['\r', '\n']).unwrap_or(rest.len());
    }

    fn peek(&self) -> Option<u8> {
        self.source.as_bytes().get(self.pos).copied()
    }

    fn error(&self, message: &'static str) -> Diag {
        let len = self.source[self.pos..]
            .chars()
            .next()
            .map_or(0, char::len_utf8);
        let span: Span = self.pos..self.pos + len;
        Diag::new("TKC_PARSE", span, message)
    }
}

fn is_key_start(byte: u8) -> bool {
    matches!(byte, b'a'..=b'z' | b'A'..=b'Z' | b'_')
}

fn is_key_continue(byte: u8) -> bool {
    is_key_start(byte) || matches!(byte, b'0'..=b'9' | b'-')
}

struct Interpolation<'a> {
    root: &'a Value,
    active: Vec<&'a str>,
    expanded: usize,
    work: usize,
}

impl<'a> Interpolation<'a> {
    fn resolve(&mut self, value: &'a Value) -> Result<Value, Diag> {
        match value {
            Value::Object(fields) => fields
                .iter()
                .map(|(key, value)| Ok((key.clone(), self.resolve(value)?)))
                .collect::<Result<_, _>>()
                .map(Value::Object),
            Value::Array(items) => items
                .iter()
                .map(|value| self.resolve(value))
                .collect::<Result<_, _>>()
                .map(Value::Array),
            Value::String(text) => {
                let mut rendered = String::new();
                self.render(text, &mut rendered)?;
                Ok(Value::String(rendered))
            }
            _ => Ok(value.clone()),
        }
    }

    fn render(&mut self, text: &'a str, out: &mut String) -> Result<(), Diag> {
        if self.active.iter().any(|active| std::ptr::eq(*active, text)) {
            return Err(interpolation_error("cyclic string interpolation"));
        }
        self.work += text.len();
        if self.active.len() >= MAX_DEPTH || self.work > MAX_INTERPOLATION_WORK {
            return Err(Diag::new(
                "TKC_LIMIT",
                0..0,
                "interpolation work or depth limit exceeded",
            ));
        }
        self.active.push(text);
        let result = self.render_contents(text, out);
        self.active.pop();
        result
    }

    fn render_contents(&mut self, mut rest: &'a str, out: &mut String) -> Result<(), Diag> {
        while let Some(dollar) = rest.find('$') {
            self.append(out, &rest[..dollar])?;
            rest = &rest[dollar + 1..];
            if let Some(next) = rest.strip_prefix('$') {
                self.append(out, "$")?;
                rest = next;
            } else if let Some(reference) = rest.strip_prefix('{') {
                let (path, next) = reference
                    .split_once('}')
                    .ok_or_else(|| interpolation_error("unclosed interpolation"))?;
                match self.lookup(path)? {
                    Value::String(text) => self.render(text, out)?,
                    Value::Number(number) => self.append(out, number)?,
                    Value::Unit(number, unit) => {
                        self.append(out, number)?;
                        self.append(out, unit)?;
                    }
                    Value::Bool(flag) => self.append(out, if *flag { "true" } else { "false" })?,
                    Value::Null => self.append(out, "null")?,
                    Value::Object(_) | Value::Array(_) => {
                        return Err(interpolation_error("interpolation target must be a scalar"));
                    }
                }
                rest = next;
            } else {
                self.append(out, "$")?;
            }
        }
        self.append(out, rest)
    }

    fn lookup(&self, path: &str) -> Result<&'a Value, Diag> {
        let mut value = self.root;
        for part in path.split('.') {
            if !part.as_bytes().first().copied().is_some_and(is_key_start)
                || !part.bytes().all(is_key_continue)
            {
                return Err(interpolation_error(
                    "expected dotted identifiers in interpolation",
                ));
            }
            let Value::Object(fields) = value else {
                return Err(interpolation_error(
                    "interpolation path must traverse objects",
                ));
            };
            value = fields.get(part).ok_or_else(|| {
                interpolation_error(format!("unknown interpolation key {part:?}"))
            })?;
        }
        Ok(value)
    }

    fn append(&mut self, out: &mut String, text: &str) -> Result<(), Diag> {
        self.expanded += text.len();
        if self.expanded > MAX_EXPANSION {
            return Err(Diag::new(
                "TKC_LIMIT",
                0..0,
                "resolved strings exceed 1 MiB",
            ));
        }
        out.push_str(text);
        Ok(())
    }
}

fn interpolation_error(message: impl Into<String>) -> Diag {
    Diag::new("TKC_INTERPOLATION", 0..0, message)
}

fn write_value(value: &Value, depth: usize, out: &mut String) {
    match value {
        Value::Object(fields) => {
            out.push('{');
            for (key, value) in fields {
                out.push('\n');
                indent(out, depth + 1);
                write_string(key, false, out);
                out.push_str(": ");
                write_value(value, depth + 1, out);
                out.push(',');
            }
            close_collection(out, depth, !fields.is_empty(), '}');
        }
        Value::Array(items) => {
            out.push('[');
            for item in items {
                out.push('\n');
                indent(out, depth + 1);
                write_value(item, depth + 1, out);
                out.push(',');
            }
            close_collection(out, depth, !items.is_empty(), ']');
        }
        Value::String(text) => write_string(text, true, out),
        Value::Number(number) => out.push_str(number),
        Value::Unit(number, unit) => {
            out.push_str(number);
            out.push_str(unit);
        }
        Value::Bool(flag) => out.push_str(if *flag { "true" } else { "false" }),
        Value::Null => out.push_str("null"),
    }
}

fn indent(out: &mut String, depth: usize) {
    for _ in 0..depth {
        out.push_str("  ");
    }
}

fn close_collection(out: &mut String, depth: usize, multiline: bool, close: char) {
    if multiline {
        out.push('\n');
        indent(out, depth);
    }
    out.push(close);
}

fn write_string(text: &str, escape_dollars: bool, out: &mut String) {
    out.push('"');
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '$' if escape_dollars => out.push_str("$$"),
            '\u{0}'..='\u{1f}' => {
                let _ = write!(out, "\\u{:04x}", u32::from(ch));
            }
            _ => out.push(ch),
        }
    }
    out.push('"');
}

enum Rule {
    Object(BTreeMap<String, Field>),
    Array(Box<Self>),
    Kind(Kind),
    Integer(i128, i128),
    Any,
}

struct Field {
    required: bool,
    rule: Rule,
}

enum PathPart<'a> {
    Key(&'a str),
    Index(usize),
}

enum Kind {
    Object,
    Array,
    String,
    Number,
    Bool,
    Null,
    Unit,
}

impl Kind {
    fn name(&self) -> &'static str {
        match self {
            Self::Object => "object",
            Self::Array => "array",
            Self::String => "string",
            Self::Number => "number",
            Self::Bool => "boolean",
            Self::Null => "null",
            Self::Unit => "unit",
        }
    }

    fn matches(&self, value: &Value) -> bool {
        match value {
            Value::Object(_) => matches!(self, Self::Object),
            Value::Array(_) => matches!(self, Self::Array),
            Value::String(_) => matches!(self, Self::String),
            Value::Number(_) => matches!(self, Self::Number),
            Value::Bool(_) => matches!(self, Self::Bool),
            Value::Null => matches!(self, Self::Null),
            Value::Unit(_, _) => matches!(self, Self::Unit),
        }
    }
}

impl Rule {
    fn compile(value: Value) -> Result<Self, Diag> {
        match value {
            Value::Object(entries) => {
                let mut fields = BTreeMap::new();
                for (mut name, value) in entries {
                    let required = !name.ends_with('?');
                    if !required {
                        name.pop();
                    }
                    let rule = Self::compile(value)?;
                    if fields.insert(name, Field { required, rule }).is_some() {
                        return Err(schema_error("field declared both required and optional"));
                    }
                }
                Ok(Self::Object(fields))
            }
            Value::Array(mut items) => {
                if items.len() != 1 {
                    return Err(schema_error(
                        "an array schema must have exactly one item rule",
                    ));
                }
                let item = items.remove(0);
                Ok(Self::Array(Box::new(Self::compile(item)?)))
            }
            Value::String(name) => Self::atom(&name),
            _ => Err(schema_error(
                "expected a type name, object rule, or array rule",
            )),
        }
    }

    fn atom(text: &str) -> Result<Self, Diag> {
        let kind = match text {
            "object" => Kind::Object,
            "array" => Kind::Array,
            "string" => Kind::String,
            "number" => Kind::Number,
            "bool" | "boolean" => Kind::Bool,
            "null" => Kind::Null,
            "unit" => Kind::Unit,
            "any" => return Ok(Self::Any),
            "int" | "integer" => return Ok(Self::Integer(i128::MIN, i128::MAX)),
            _ => {
                let range = text
                    .strip_prefix("int[")
                    .or_else(|| text.strip_prefix("integer["))
                    .and_then(|text| text.strip_suffix(']'))
                    .ok_or_else(|| {
                        schema_error("unknown schema type or malformed integer range")
                    })?;
                let (lower, upper) = range
                    .split_once("..")
                    .ok_or_else(|| schema_error("integer range must use lower..upper"))?;
                let lower = range_bound(lower)?;
                let upper = range_bound(upper)?;
                if lower > upper {
                    return Err(schema_error(
                        "integer range has lower bound above upper bound",
                    ));
                }
                return Ok(Self::Integer(lower, upper));
            }
        };
        Ok(Self::Kind(kind))
    }

    fn check<'a>(
        &'a self,
        value: &Value,
        path: &mut Vec<PathPart<'a>>,
        steps: &mut usize,
    ) -> Result<(), Diag> {
        validation_step(steps)?;
        match self {
            Self::Any => Ok(()),
            Self::Kind(kind) if kind.matches(value) => Ok(()),
            Self::Kind(kind) => Err(mismatch(path, format_args!("expected {}", kind.name()))),
            Self::Integer(lower, upper) => match value {
                Value::Number(number)
                    if integer(number)
                        .is_some_and(|number| (*lower..=*upper).contains(&number)) =>
                {
                    Ok(())
                }
                _ => Err(mismatch(
                    path,
                    format_args!("expected an integer in {lower}..{upper}"),
                )),
            },
            Self::Object(fields) => {
                let Value::Object(values) = value else {
                    return Err(mismatch(path, "expected object"));
                };
                for (key, field) in fields {
                    validation_step(steps)?;
                    path.push(PathPart::Key(key));
                    match values.get(key) {
                        Some(value) => field.rule.check(value, path, steps)?,
                        None if field.required => {
                            return Err(mismatch(path, "missing required field"));
                        }
                        None => {}
                    }
                    path.pop();
                }
                for key in values.keys() {
                    validation_step(steps)?;
                    if !fields.contains_key(key) {
                        if key.len() <= 128 {
                            return Err(mismatch(path, format_args!("unexpected field {key:?}")));
                        }
                        return Err(mismatch(
                            path,
                            "unexpected field with a name over 128 bytes",
                        ));
                    }
                }
                Ok(())
            }
            Self::Array(rule) => {
                let Value::Array(items) = value else {
                    return Err(mismatch(path, "expected array"));
                };
                for (index, value) in items.iter().enumerate() {
                    path.push(PathPart::Index(index));
                    rule.check(value, path, steps)?;
                    path.pop();
                }
                Ok(())
            }
        }
    }
}

fn integer(text: &str) -> Option<i128> {
    if text.len() > 40 {
        return None;
    }
    let digits = text.strip_prefix('-').unwrap_or(text);
    if digits.is_empty()
        || (digits.len() > 1 && digits.starts_with('0'))
        || !digits.bytes().all(|byte| byte.is_ascii_digit())
    {
        return None;
    }
    text.parse().ok()
}

fn range_bound(text: &str) -> Result<i128, Diag> {
    integer(text.trim())
        .ok_or_else(|| schema_error("integer range bound must be a signed 128-bit integer"))
}

fn validation_step(steps: &mut usize) -> Result<(), Diag> {
    if *steps == 0 {
        return Err(Diag::new(
            "TKC_LIMIT",
            0..0,
            "schema validation step limit exceeded",
        ));
    }
    *steps -= 1;
    Ok(())
}

fn schema_error(message: &'static str) -> Diag {
    Diag::new("TKC_SCHEMA", 0..0, message)
}

fn mismatch(path: &[PathPart<'_>], message: impl std::fmt::Display) -> Diag {
    let mut text = String::from("$");
    for part in path {
        match part {
            PathPart::Key(key) => {
                let _ = write!(text, "[{key:?}]");
            }
            PathPart::Index(index) => {
                let _ = write!(text, "[{index}]");
            }
        }
    }
    Diag::new("TKC_VALIDATION", 0..0, format!("{text}: {message}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const MANIFEST: &str = include_str!("../docs/TKC.md");

    #[test]
    fn documented_manifest_and_schema_agree() {
        let mut examples = MANIFEST.split("```tkc\n").skip(1);
        let manifest = examples.next().unwrap().split("```").next().unwrap();
        let schema = examples.next().unwrap().split("```").next().unwrap();
        let value = parse(manifest).unwrap();
        validate(&value, schema).unwrap();
        assert_eq!(parse(&serialize(&value)).unwrap(), value);
        let Value::Object(fields) = value else {
            panic!("manifest must be an object");
        };
        assert_eq!(fields["target"], Value::String("build/hello".into()));
        assert_eq!(fields["timeout"], Value::Unit("250".into(), "ms".into()));
    }

    #[test]
    fn formatting_preserves_strings_and_orders_keys() {
        let value = parse(r#"{ z: "$${x} $$x \uD83D\uDE00 \u0000", "$a": 1.0e+2 }"#).unwrap();
        let formatted = serialize(&value);
        assert!(formatted.starts_with("{\n  \"$a\": 1.0e+2,\n"));
        assert!(formatted.contains(r#""$${x} $$x 😀 \u0000""#));
        assert_eq!(parse(&formatted).unwrap(), value);
    }

    #[test]
    fn rejects_malformed_sources() {
        for source in [
            "",
            "[1 2]",
            "[1,,2]",
            "{ a: 1, a: 2 }",
            "{ a: 1",
            "{é: 1}",
            "{ a: 01 }",
            "true trailing",
            "/* unclosed",
            r#""\uD800""#,
        ] {
            let error = parse(source).unwrap_err();
            assert_eq!(error.code, "TKC_PARSE", "{source}");
            assert!(source.is_char_boundary(error.span.start));
            assert!(source.is_char_boundary(error.span.end));
        }
    }

    #[test]
    fn interpolation_handles_forward_and_escaped_references() {
        let source = r#"
            greeting = "${user.title}: ${ready} ${timeout} ${nothing}"
            user = { title: "${name} $${literal}" }
            ready = true
            timeout = 2s
            nothing = null
            name = "Tick"
        "#;
        let Value::Object(fields) = parse(source).unwrap() else {
            panic!("expected object");
        };
        assert_eq!(
            fields["greeting"],
            Value::String("Tick ${literal}: true 2s null".into())
        );
        for source in [
            r#"a = "${a}""#,
            r#"{ a: "${b.c}", b: { c: "${a}" } }"#,
            r#"a = "${unknown}""#,
            r#"{ a: "${b}", b: [] }"#,
            r#"a = "${invalid path}""#,
        ] {
            assert_eq!(parse(source).unwrap_err().code, "TKC_INTERPOLATION");
        }
    }

    #[test]
    fn bounded_parsing_and_expansion() {
        let nested = |count| format!("{}null{}", "[".repeat(count), "]".repeat(count));
        assert!(parse(&nested(MAX_DEPTH)).is_ok());
        assert_eq!(parse(&nested(MAX_DEPTH + 1)).unwrap_err().code, "TKC_LIMIT");
        let wide = format!("[{}]", "0,".repeat(MAX_NODES));
        assert_eq!(parse(&wide).unwrap_err().code, "TKC_LIMIT");
        assert_eq!(
            parse(&" ".repeat(MAX_INPUT + 1)).unwrap_err().code,
            "TKC_LIMIT"
        );

        let mut source = String::from("x0 = \"1234567890\"\n");
        for index in 1..=18 {
            let reference = format!("${{x{}}}", index - 1);
            writeln!(source, "x{index} = \"{reference}{reference}\"").unwrap();
        }
        assert_eq!(parse(&source).unwrap_err().code, "TKC_LIMIT");
    }

    #[test]
    fn schemas_enforce_shape_and_inclusive_i128_ranges() {
        let schema = "{ ports: [int[-1..65535]], note?: string }";
        let good = parse("{ ports: [-1, 65535] }").unwrap();
        assert!(validate(&good, schema).is_ok());
        for bad in [
            "{ ports: [65536] }",
            "{ ports: [1.0] }",
            "{ ports: [1e1] }",
            "{ ports: [1ms] }",
            "{ ports: [], note: 3 }",
            "{ ports: [], typo: null }",
            "{}",
        ] {
            let diag = validate(&parse(bad).unwrap(), schema).unwrap_err();
            assert_eq!(diag.code, "TKC_VALIDATION");
        }
        let min = parse("-170141183460469231731687303715884105728").unwrap();
        assert!(validate(&min, "int").is_ok());
        let max = parse("170141183460469231731687303715884105727").unwrap();
        assert!(validate(&max, "int").is_ok());
        let overflow = parse("170141183460469231731687303715884105728").unwrap();
        assert!(validate(&overflow, "int").is_err());

        for invalid in ["int[2..1]", "[]", "{ typo?: sting }", "{ a: int, a?: int }"] {
            assert_eq!(validate(&good, invalid).unwrap_err().code, "TKC_SCHEMA");
        }
        let huge = Value::Array(vec![Value::Null; MAX_VALIDATION_STEPS]);
        assert_eq!(validate(&huge, "[null]").unwrap_err().code, "TKC_LIMIT");
    }
}
