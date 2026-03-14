use aeromiku_core::error::ProtocolError;
use bytes::{BufMut, BytesMut};

// AMF0 type markers
pub const TYPE_NUMBER: u8 = 0x00;
pub const TYPE_BOOLEAN: u8 = 0x01;
pub const TYPE_STRING: u8 = 0x02;
pub const TYPE_OBJECT: u8 = 0x03;
pub const TYPE_NULL: u8 = 0x05;
pub const TYPE_UNDEFINED: u8 = 0x06;
pub const TYPE_ECMA_ARRAY: u8 = 0x08;
pub const TYPE_OBJECT_END: u8 = 0x09;
pub const TYPE_STRICT_ARRAY: u8 = 0x0A;
pub const TYPE_LONG_STRING: u8 = 0x0C;
pub const TYPE_UNSUPPORTED: u8 = 0x0D;

pub const OBJECT_END_BYTES: [u8; 3] = [0x00, 0x00, TYPE_OBJECT_END];

// AMF0 Value type

#[derive(Debug, Clone, PartialEq)]
pub enum Amf0Value {
    Number(f64),
    Boolean(bool),
    String(String),
    Object(Vec<ObjectPair>),
    Null,
    Undefined,
    EcmaArray(Vec<ObjectPair>),
    StrictArray(Vec<Amf0Value>),
}

impl Amf0Value {
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(s) => Some(s),
            _ => None,
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Self::Number(n) => Some(*n),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ObjectPair {
    pub key: String,
    pub value: Amf0Value,
}

pub type ObjectPairArray = Vec<ObjectPair>;

pub trait ObjectPairArrayExt {
    fn find(&self, key: &str) -> Option<&Amf0Value>;
    fn find_string(&self, key: &str) -> Result<&str, ProtocolError>;
    fn find_number(&self, key: &str) -> Result<f64, ProtocolError>;
}

impl ObjectPairArrayExt for ObjectPairArray {
    fn find(&self, key: &str) -> Option<&Amf0Value> {
        self.iter().find(|p| p.key == key).map(|p| &p.value)
    }

    fn find_string(&self, key: &str) -> Result<&str, ProtocolError> {
        self.find(key)
            .and_then(|v| v.as_str())
            .ok_or_else(|| ProtocolError::AmfNotExist(key.to_owned()))
    }

    fn find_number(&self, key: &str) -> Result<f64, ProtocolError> {
        self.find(key)
            .and_then(|v| v.as_f64())
            .ok_or_else(|| ProtocolError::AmfNotExist(key.to_owned()))
    }
}

// AMF0 Writer

pub fn write_number(out: &mut BytesMut, val: f64) {
    out.put_u8(TYPE_NUMBER);
    out.put_f64(val);
}

pub fn write_boolean(out: &mut BytesMut, val: bool) {
    out.put_u8(TYPE_BOOLEAN);
    out.put_u8(if val { 1 } else { 0 });
}

pub fn write_string(out: &mut BytesMut, val: &str) {
    if val.len() < 65536 {
        out.put_u8(TYPE_STRING);
        out.put_u16(val.len() as u16);
    } else {
        out.put_u8(TYPE_LONG_STRING);
        out.put_u32(val.len() as u32);
    }
    out.put_slice(val.as_bytes());
}

pub fn write_null(out: &mut BytesMut) {
    out.put_u8(TYPE_NULL);
}

pub fn write_object(out: &mut BytesMut, pairs: &[ObjectPair]) {
    out.put_u8(TYPE_OBJECT);
    for pair in pairs {
        out.put_u16(pair.key.len() as u16);
        out.put_slice(pair.key.as_bytes());
        match &pair.value {
            Amf0Value::String(s) => write_string(out, s),
            Amf0Value::Number(n) => write_number(out, *n),
            Amf0Value::Boolean(b) => write_boolean(out, *b),
            Amf0Value::Null => write_null(out),
            _ => {}
        }
    }
    out.put_slice(&OBJECT_END_BYTES);
}

// AMF0 Reader

pub fn read_string_without_type(b: &[u8]) -> Result<(String, usize), ProtocolError> {
    if b.len() < 2 {
        return Err(ProtocolError::AmfTooShort);
    }
    let len = u16::from_be_bytes([b[0], b[1]]) as usize;
    if b.len() < 2 + len {
        return Err(ProtocolError::AmfTooShort);
    }
    let s = String::from_utf8_lossy(&b[2..2 + len]).into_owned();
    Ok((s, 2 + len))
}

pub fn read_long_string_without_type(b: &[u8]) -> Result<(String, usize), ProtocolError> {
    if b.len() < 4 {
        return Err(ProtocolError::AmfTooShort);
    }
    let len = u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as usize;
    if b.len() < 4 + len {
        return Err(ProtocolError::AmfTooShort);
    }
    let s = String::from_utf8_lossy(&b[4..4 + len]).into_owned();
    Ok((s, 4 + len))
}

pub fn read_string(b: &[u8]) -> Result<(String, usize), ProtocolError> {
    if b.is_empty() {
        return Err(ProtocolError::AmfTooShort);
    }
    match b[0] {
        TYPE_STRING => {
            let (s, l) = read_string_without_type(&b[1..])?;
            Ok((s, 1 + l))
        }
        TYPE_LONG_STRING => {
            let (s, l) = read_long_string_without_type(&b[1..])?;
            Ok((s, 1 + l))
        }
        _ => Err(ProtocolError::AmfInvalidType(b[0])),
    }
}

pub fn read_number(b: &[u8]) -> Result<(f64, usize), ProtocolError> {
    if b.len() < 9 {
        return Err(ProtocolError::AmfTooShort);
    }
    if b[0] != TYPE_NUMBER {
        return Err(ProtocolError::AmfInvalidType(b[0]));
    }
    let val = f64::from_be_bytes([b[1], b[2], b[3], b[4], b[5], b[6], b[7], b[8]]);
    Ok((val, 9))
}

pub fn read_boolean(b: &[u8]) -> Result<(bool, usize), ProtocolError> {
    if b.len() < 2 {
        return Err(ProtocolError::AmfTooShort);
    }
    if b[0] != TYPE_BOOLEAN {
        return Err(ProtocolError::AmfInvalidType(b[0]));
    }
    Ok((b[1] != 0, 2))
}

pub fn read_null(b: &[u8]) -> Result<usize, ProtocolError> {
    if b.is_empty() {
        return Err(ProtocolError::AmfTooShort);
    }
    if b[0] != TYPE_NULL {
        return Err(ProtocolError::AmfInvalidType(b[0]));
    }
    Ok(1)
}

pub fn read_object(b: &[u8]) -> Result<(ObjectPairArray, usize), ProtocolError> {
    if b.is_empty() {
        return Err(ProtocolError::AmfTooShort);
    }
    if b[0] != TYPE_OBJECT {
        return Err(ProtocolError::AmfInvalidType(b[0]));
    }

    let mut idx = 1;
    let mut pairs = Vec::new();
    loop {
        if b.len() - idx >= 3 && b[idx..idx + 3] == OBJECT_END_BYTES {
            return Ok((pairs, idx + 3));
        }
        let (key, kl) = read_string_without_type(&b[idx..])?;
        idx += kl;
        let (val, vl) = read_value(&b[idx..])?;
        idx += vl;
        pairs.push(ObjectPair { key, value: val });
    }
}

pub fn read_ecma_array(b: &[u8]) -> Result<(ObjectPairArray, usize), ProtocolError> {
    if b.len() < 5 {
        return Err(ProtocolError::AmfTooShort);
    }
    if b[0] != TYPE_ECMA_ARRAY {
        return Err(ProtocolError::AmfInvalidType(b[0]));
    }
    let count = u32::from_be_bytes([b[1], b[2], b[3], b[4]]) as usize;
    let mut idx = 5;
    let mut pairs = Vec::with_capacity(count);
    for _ in 0..count {
        let (key, kl) = read_string_without_type(&b[idx..])?;
        idx += kl;
        let (val, vl) = read_value(&b[idx..])?;
        idx += vl;
        pairs.push(ObjectPair { key, value: val });
    }
    // Skip optional object-end marker
    if b.len() - idx >= 3 && b[idx..idx + 3] == OBJECT_END_BYTES {
        idx += 3;
    }
    Ok((pairs, idx))
}

pub fn read_value(b: &[u8]) -> Result<(Amf0Value, usize), ProtocolError> {
    if b.is_empty() {
        return Err(ProtocolError::AmfTooShort);
    }
    match b[0] {
        TYPE_NUMBER => {
            let (v, l) = read_number(b)?;
            Ok((Amf0Value::Number(v), l))
        }
        TYPE_BOOLEAN => {
            let (v, l) = read_boolean(b)?;
            Ok((Amf0Value::Boolean(v), l))
        }
        TYPE_STRING | TYPE_LONG_STRING => {
            let (v, l) = read_string(b)?;
            Ok((Amf0Value::String(v), l))
        }
        TYPE_OBJECT => {
            let (v, l) = read_object(b)?;
            Ok((Amf0Value::Object(v), l))
        }
        TYPE_ECMA_ARRAY => {
            let (v, l) = read_ecma_array(b)?;
            Ok((Amf0Value::EcmaArray(v), l))
        }
        TYPE_NULL => Ok((Amf0Value::Null, 1)),
        TYPE_UNDEFINED | TYPE_UNSUPPORTED => Ok((Amf0Value::Undefined, 1)),
        TYPE_STRICT_ARRAY => {
            if b.len() < 5 {
                return Err(ProtocolError::AmfTooShort);
            }
            let count = u32::from_be_bytes([b[1], b[2], b[3], b[4]]) as usize;
            let mut idx = 5;
            let mut arr = Vec::with_capacity(count);
            for _ in 0..count {
                let (val, vl) = read_value(&b[idx..])?;
                idx += vl;
                arr.push(val);
            }
            Ok((Amf0Value::StrictArray(arr), idx))
        }
        _ => Err(ProtocolError::AmfInvalidType(b[0])),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_number() {
        let mut buf = BytesMut::new();
        write_number(&mut buf, 42.0);
        let (val, len) = read_number(&buf).unwrap();
        assert_eq!(val, 42.0);
        assert_eq!(len, 9);
    }

    #[test]
    fn roundtrip_string() {
        let mut buf = BytesMut::new();
        write_string(&mut buf, "hello");
        let (val, len) = read_string(&buf).unwrap();
        assert_eq!(val, "hello");
        assert_eq!(len, 1 + 2 + 5);
    }

    #[test]
    fn roundtrip_object() {
        let mut buf = BytesMut::new();
        let pairs = vec![
            ObjectPair {
                key: "app".to_string(),
                value: Amf0Value::String("live".to_string()),
            },
            ObjectPair {
                key: "fpad".to_string(),
                value: Amf0Value::Boolean(false),
            },
        ];
        write_object(&mut buf, &pairs);
        let (parsed, _) = read_object(&buf).unwrap();
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].key, "app");
        assert_eq!(parsed[0].value, Amf0Value::String("live".to_string()));
    }
}
