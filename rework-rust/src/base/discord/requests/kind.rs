//! The number telling Discord what a thing is, set by its Rust type.
use runique::{prelude::Serialize, serde::Serializer};

#[derive(Clone, Copy)]
pub struct Kind<const NUMBER: u8>;

impl<const NUMBER: u8> Serialize for Kind<NUMBER> {
    fn serialize<S: Serializer>(&self, out: S) -> Result<S::Ok, S::Error> {
        out.serialize_u8(NUMBER)
    }
}
