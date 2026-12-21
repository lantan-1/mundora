//! Small JSON reader for glTF. Keep the cursor on UTF-8 character boundaries.
use crate::Result;
use std::collections::BTreeMap;

#[derive(Debug)]
pub enum Json {
    Object(BTreeMap<String, Json>),
    Array(Vec<Json>),
    String(String),
    Number(f64),
    Bool(bool),
    Null,
}

impl Json {
    pub fn get(&self, key: &str) -> Result<Option<&Self>> {
        match self {
            Self::Object(map) => Ok(map.get(key)),
            _ => Err(format!("expected object containing {key}")),
        }
    }

    pub fn field(&self, key: &str) -> Result<&Self> {
        self.get(key)?.ok_or_else(|| format!("missing {key}"))
    }

    pub fn array(&self) -> Result<&[Self]> {
        match self {
            Self::Array(items) => Ok(items),
            _ => Err("expected array".into()),
        }
    }

    pub fn list(&self, key: &str) -> Result<&[Self]> {
        self.get(key)?.map(Self::array).unwrap_or(Ok(&[]))
    }

    pub fn at(&self, key: &str, index: usize) -> Result<&Self> {
        self.list(key)?.get(index).ok_or_else(|| format!("{key}[{index}] out of range"))
    }

    pub fn boolean(&self) -> Result<bool> {
        match self {
            Self::Bool(b) => Ok(*b),
            _ => Err("expected boolean".into()),
        }
    }

    pub fn string(&self) -> Result<&str> {
        match self {
            Self::String(s) => Ok(s),
            _ => Err("expected string".into()),
        }
    }

    pub fn index(&self) -> Result<usize> {
        match self {
            Self::Number(n) if n.fract() == 0. && (0.0..=u32::MAX as f64).contains(n) => Ok(*n as usize),
            _ => Err("expected unsigned integer".into()),
        }
    }

    pub fn uint(&self, key: &str, default: usize) -> Result<usize> {
        self.get(key)?.map(Self::index).unwrap_or(Ok(default))
    }

    pub fn float(&self) -> Result<f32> {
        match self {
            Self::Number(n) if (*n as f32).is_finite() => Ok(*n as f32),
            _ => Err("expected finite f32".into()),
        }
    }

    pub fn vector<const N: usize>(&self) -> Result<[f32; N]> {
        let items = self.array()?;
        if items.len() != N {
            return Err(format!("expected {N} numbers"));
        }
        let mut out = [0.; N];
        for (dst, value) in out.iter_mut().zip(items) {
            *dst = value.float()?;
        }
        Ok(out)
    }
}

pub fn parse(bytes: &[u8]) -> Result<Json> {
    let source = std::str::from_utf8(bytes).map_err(|e| e.to_string())?;
    let mut p = Parser(source);
    let result = p.value(0).and_then(|value| {
        p.space();
        if p.0.is_empty() { Ok(value) } else { Err("trailing input".into()) }
    });
    result.map_err(|e| format!("JSON byte {}: {e}", source.len() - p.0.len()))
}

struct Parser<'a>(&'a str);

impl Parser<'_> {
    fn eat(&mut self, token: &str) -> bool {
        if let Some(rest) = self.0.strip_prefix(token) {
            self.0 = rest;
            true
        } else {
            false
        }
    }

    fn expect(&mut self, token: &str) -> Result<()> {
        if self.eat(token) { Ok(()) } else { Err(format!("expected {token}")) }
    }

    fn space(&mut self) {
        self.0 = self.0.trim_start_matches([' ', '\t', '\r', '\n']);
    }

    fn value(&mut self, depth: usize) -> Result<Json> {
        if depth > 96 {
            return Err("too deeply nested".into());
        }
        self.space();
        if self.eat("{") {
            let mut map = BTreeMap::new();
            self.space();
            if !self.eat("}") {
                loop {
                    self.space();
                    let key = self.string()?;
                    self.space();
                    self.expect(":")?;
                    if map.insert(key, self.value(depth + 1)?).is_some() {
                        return Err("duplicate key".into());
                    }
                    self.space();
                    if self.eat("}") {
                        break;
                    }
                    self.expect(",")?;
                }
            }
            Ok(Json::Object(map))
        } else if self.eat("[") {
            let mut items = Vec::new();
            self.space();
            if !self.eat("]") {
                loop {
                    items.push(self.value(depth + 1)?);
                    self.space();
                    if self.eat("]") {
                        break;
                    }
                    self.expect(",")?;
                }
            }
            Ok(Json::Array(items))
        } else if self.0.starts_with('"') {
            self.string().map(Json::String)
        } else if self.eat("null") {
            Ok(Json::Null)
        } else if self.eat("true") {
            Ok(Json::Bool(true))
        } else if self.eat("false") {
            Ok(Json::Bool(false))
        } else {
            self.number()
        }
    }

    fn digits(&mut self) -> Result<()> {
        let rest = self.0.trim_start_matches(|c: char| c.is_ascii_digit());
        if rest.len() == self.0.len() {
            return Err("expected digits".into());
        }
        self.0 = rest;
        Ok(())
    }

    fn number(&mut self) -> Result<Json> {
        let start = self.0;
        self.eat("-");
        if !self.eat("0") {
            self.digits()?;
        }
        if self.eat(".") {
            self.digits()?;
        }
        if self.eat("e") || self.eat("E") {
            if !self.eat("+") {
                self.eat("-");
            }
            self.digits()?;
        }
        start[..start.len() - self.0.len()].parse().map(Json::Number).map_err(|_| "invalid number".into())
    }

    fn hex4(&mut self) -> Result<u16> {
        let digits = self.0.get(..4).ok_or("short unicode escape")?;
        if !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err("invalid unicode escape".into());
        }
        self.0 = &self.0[4..];
        Ok(u16::from_str_radix(digits, 16).unwrap())
    }

    fn string(&mut self) -> Result<String> {
        self.expect("\"")?;
        let mut out = String::new();
        loop {
            let n = self.0.find(['"', '\\']).ok_or("unterminated string")?;
            let (text, rest) = self.0.split_at(n);
            if text.bytes().any(|b| b < 32) {
                return Err("control character in string".into());
            }
            out.push_str(text);
            self.0 = rest;
            if self.eat("\"") {
                return Ok(out);
            }
            let escape = self.0.chars().nth(1).ok_or("short escape")?;
            self.0 = &self.0[1 + escape.len_utf8()..];
            out.push(match escape {
                '"' | '\\' | '/' => escape,
                'b' => '\x08', 'f' => '\x0c', 'n' => '\n', 'r' => '\r', 't' => '\t',
                'u' => {
                    let mut code = self.hex4()? as u32;
                    if (0xd800..=0xdbff).contains(&code) {
                        self.expect("\\u")?;
                        let low = self.hex4()? as u32;
                        if !(0xdc00..=0xdfff).contains(&low) {
                            return Err("invalid surrogate pair".into());
                        }
                        code = 0x10000 + (code - 0xd800) * 1024 + low - 0xdc00;
                    }
                    char::from_u32(code).ok_or("invalid unicode scalar")?
                }
                _ => return Err("invalid escape".into()),
            });
        }
    }
}
