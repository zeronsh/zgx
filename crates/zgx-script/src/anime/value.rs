//! Animated values ([`zgx_anime::value`]) whose jumping values are a
//! script's.
use crate::value::Value;
pub(crate) use zgx_anime::value::*;

pub(crate) type V = zgx_anime::value::V<Value>;
pub(crate) type Raw = zgx_anime::value::Raw<Value>;
pub(crate) type RawKind = zgx_anime::value::RawKind<Value>;

impl Discrete for Value {
    fn text(text: &str) -> Self {
        Value::Str(text.into())
    }
}

/// A value as written: `100`, `"50%"`, `"+=1turn"`, `"#f80"`, `"10px 20px"`.
pub(crate) fn parse_str(text: &str) -> Raw {
    zgx_anime::value::parse_str(text)
}

/// A script's value as written, a string parsed as [`parse_str`].
pub(crate) fn parse(value: &Value) -> Raw {
    match value {
        Value::Num(n) => Raw {
            op: Op::Set,
            kind: RawKind::Num(*n, None),
        },
        Value::Bool(b) => Raw {
            op: Op::Set,
            kind: RawKind::Num(*b as u8 as f64, None),
        },
        Value::Str(s) => parse_str(s),
        other => Raw {
            op: Op::Set,
            kind: RawKind::Other(other.clone()),
        },
    }
}
