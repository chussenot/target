//! Canonical JSON written while the value is serialized: no tree of the whole document is
//! built. An object is the one thing that cannot be written as it comes, since its members
//! are sorted: each object writes its members to a buffer of its own and copies them out
//! in key order when it ends.
//!
//! The writer accepts what it is sure to write as [`super::write_value`] would, and refuses
//! everything else with [`Refused`]: the caller then takes the other way, which answers or
//! reports the error. So the refusal carries no reason.

use std::borrow::Cow;
use std::fmt;

use serde::ser::{self, Impossible, Serialize};

use super::{MAX_SAFE_INTEGER, key_order, write_string};

/// The value is not one this writer writes.
#[derive(Debug)]
pub(super) struct Refused;

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("not written directly")
    }
}

impl std::error::Error for Refused {}

impl ser::Error for Refused {
    fn custom<T: fmt::Display>(_: T) -> Self {
        Self
    }
}

/// The names `serde_json` gives its own number and raw-value types when it serializes them
/// through a struct: they mean something to its serializers only.
const PRIVATE: &str = "$serde_json::private::";

/// Writes one value at the end of `out`.
pub(super) struct Writer<'a> {
    out: &'a mut Vec<u8>,
}

impl<'a> Writer<'a> {
    pub(super) const fn new(out: &'a mut Vec<u8>) -> Self {
        Self { out }
    }

    fn unsigned(self, value: u64) -> Result<(), Refused> {
        if value > MAX_SAFE_INTEGER {
            return Err(Refused);
        }
        self.out.extend_from_slice(value.to_string().as_bytes());
        Ok(())
    }

    fn signed(self, value: i64) -> Result<(), Refused> {
        if value.unsigned_abs() > MAX_SAFE_INTEGER {
            return Err(Refused);
        }
        self.out.extend_from_slice(value.to_string().as_bytes());
        Ok(())
    }

    /// `{"variant":`, for the three kinds of variant that hold something.
    fn open_variant(out: &mut Vec<u8>, variant: &str) {
        out.push(b'{');
        write_string(variant, out);
        out.push(b':');
    }
}

impl<'a> ser::Serializer for Writer<'a> {
    type Ok = ();
    type Error = Refused;
    type SerializeSeq = Array<'a>;
    type SerializeTuple = Array<'a>;
    type SerializeTupleStruct = Array<'a>;
    type SerializeTupleVariant = Array<'a>;
    type SerializeMap = Object<'a>;
    type SerializeStruct = Object<'a>;
    type SerializeStructVariant = Object<'a>;

    fn serialize_bool(self, value: bool) -> Result<(), Refused> {
        self.out
            .extend_from_slice(if value { b"true" } else { b"false" });
        Ok(())
    }

    fn serialize_i8(self, value: i8) -> Result<(), Refused> {
        self.signed(i64::from(value))
    }

    fn serialize_i16(self, value: i16) -> Result<(), Refused> {
        self.signed(i64::from(value))
    }

    fn serialize_i32(self, value: i32) -> Result<(), Refused> {
        self.signed(i64::from(value))
    }

    fn serialize_i64(self, value: i64) -> Result<(), Refused> {
        self.signed(value)
    }

    fn serialize_u8(self, value: u8) -> Result<(), Refused> {
        self.unsigned(u64::from(value))
    }

    fn serialize_u16(self, value: u16) -> Result<(), Refused> {
        self.unsigned(u64::from(value))
    }

    fn serialize_u32(self, value: u32) -> Result<(), Refused> {
        self.unsigned(u64::from(value))
    }

    fn serialize_u64(self, value: u64) -> Result<(), Refused> {
        self.unsigned(value)
    }

    // A float is an error or, when it is not finite, `null`: the other way says which.
    fn serialize_f32(self, _: f32) -> Result<(), Refused> {
        Err(Refused)
    }

    fn serialize_f64(self, _: f64) -> Result<(), Refused> {
        Err(Refused)
    }

    fn serialize_char(self, value: char) -> Result<(), Refused> {
        write_string(value.encode_utf8(&mut [0; 4]), self.out);
        Ok(())
    }

    fn serialize_str(self, value: &str) -> Result<(), Refused> {
        write_string(value, self.out);
        Ok(())
    }

    fn serialize_bytes(self, _: &[u8]) -> Result<(), Refused> {
        Err(Refused)
    }

    fn serialize_none(self) -> Result<(), Refused> {
        self.serialize_unit()
    }

    fn serialize_some<T: Serialize + ?Sized>(self, value: &T) -> Result<(), Refused> {
        value.serialize(self)
    }

    fn serialize_unit(self) -> Result<(), Refused> {
        self.out.extend_from_slice(b"null");
        Ok(())
    }

    fn serialize_unit_struct(self, _: &'static str) -> Result<(), Refused> {
        self.serialize_unit()
    }

    fn serialize_unit_variant(
        self,
        _: &'static str,
        _: u32,
        variant: &'static str,
    ) -> Result<(), Refused> {
        self.serialize_str(variant)
    }

    fn serialize_newtype_struct<T: Serialize + ?Sized>(
        self,
        _: &'static str,
        value: &T,
    ) -> Result<(), Refused> {
        value.serialize(self)
    }

    fn serialize_newtype_variant<T: Serialize + ?Sized>(
        self,
        _: &'static str,
        _: u32,
        variant: &'static str,
        value: &T,
    ) -> Result<(), Refused> {
        Self::open_variant(self.out, variant);
        value.serialize(Writer::new(self.out))?;
        self.out.push(b'}');
        Ok(())
    }

    fn serialize_seq(self, _: Option<usize>) -> Result<Array<'a>, Refused> {
        Ok(Array::open(self.out, b"]"))
    }

    fn serialize_tuple(self, length: usize) -> Result<Array<'a>, Refused> {
        self.serialize_seq(Some(length))
    }

    fn serialize_tuple_struct(self, _: &'static str, length: usize) -> Result<Array<'a>, Refused> {
        self.serialize_seq(Some(length))
    }

    fn serialize_tuple_variant(
        self,
        _: &'static str,
        _: u32,
        variant: &'static str,
        _: usize,
    ) -> Result<Array<'a>, Refused> {
        Self::open_variant(self.out, variant);
        Ok(Array::open(self.out, b"]}"))
    }

    fn serialize_map(self, _: Option<usize>) -> Result<Object<'a>, Refused> {
        Ok(Object::open(self.out, b"}"))
    }

    fn serialize_struct(self, name: &'static str, _: usize) -> Result<Object<'a>, Refused> {
        if name.starts_with(PRIVATE) {
            return Err(Refused);
        }
        Ok(Object::open(self.out, b"}"))
    }

    fn serialize_struct_variant(
        self,
        _: &'static str,
        _: u32,
        variant: &'static str,
        _: usize,
    ) -> Result<Object<'a>, Refused> {
        Self::open_variant(self.out, variant);
        Ok(Object::open(self.out, b"}}"))
    }
}

/// An array being written: its items go to `out` as they come.
pub(super) struct Array<'a> {
    out: &'a mut Vec<u8>,
    close: &'static [u8],
    empty: bool,
}

impl<'a> Array<'a> {
    fn open(out: &'a mut Vec<u8>, close: &'static [u8]) -> Self {
        out.push(b'[');
        Self {
            out,
            close,
            empty: true,
        }
    }

    fn item<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Refused> {
        if !self.empty {
            self.out.push(b',');
        }
        self.empty = false;
        value.serialize(Writer::new(self.out))
    }

    fn close(self) {
        self.out.extend_from_slice(self.close);
    }
}

impl ser::SerializeSeq for Array<'_> {
    type Ok = ();
    type Error = Refused;

    fn serialize_element<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Refused> {
        self.item(value)
    }

    fn end(self) -> Result<(), Refused> {
        self.close();
        Ok(())
    }
}

impl ser::SerializeTuple for Array<'_> {
    type Ok = ();
    type Error = Refused;

    fn serialize_element<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Refused> {
        self.item(value)
    }

    fn end(self) -> Result<(), Refused> {
        self.close();
        Ok(())
    }
}

impl ser::SerializeTupleStruct for Array<'_> {
    type Ok = ();
    type Error = Refused;

    fn serialize_field<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Refused> {
        self.item(value)
    }

    fn end(self) -> Result<(), Refused> {
        self.close();
        Ok(())
    }
}

impl ser::SerializeTupleVariant for Array<'_> {
    type Ok = ();
    type Error = Refused;

    fn serialize_field<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Refused> {
        self.item(value)
    }

    fn end(self) -> Result<(), Refused> {
        self.close();
        Ok(())
    }
}

/// An object being written: the values of its members wait in `values`, one after the
/// other, until the object ends and they are copied to `out` in the order of their keys.
pub(super) struct Object<'a> {
    out: &'a mut Vec<u8>,
    close: &'static [u8],
    values: Vec<u8>,
    /// Each member: its key and where its value starts in `values`. It ends where the next
    /// one starts.
    members: Vec<(Cow<'static, str>, usize)>,
    /// The key of a map entry whose value has not come yet.
    pending: Option<String>,
}

impl<'a> Object<'a> {
    fn open(out: &'a mut Vec<u8>, close: &'static [u8]) -> Self {
        Self {
            out,
            close,
            values: Vec::new(),
            members: Vec::new(),
            pending: None,
        }
    }

    fn member<T: Serialize + ?Sized>(
        &mut self,
        key: Cow<'static, str>,
        value: &T,
    ) -> Result<(), Refused> {
        self.members.push((key, self.values.len()));
        value.serialize(Writer::new(&mut self.values))
    }

    fn close(self) -> Result<(), Refused> {
        let mut order: Vec<usize> = (0..self.members.len()).collect();
        order.sort_by(|&a, &b| key_order(&self.members[a].0, &self.members[b].0));
        // Two members of one name: the tree keeps the last one. Left to it.
        if order
            .windows(2)
            .any(|pair| self.members[pair[0]].0 == self.members[pair[1]].0)
        {
            return Err(Refused);
        }
        self.out.push(b'{');
        for (position, &member) in order.iter().enumerate() {
            if position > 0 {
                self.out.push(b',');
            }
            let (key, start) = &self.members[member];
            let end = self
                .members
                .get(member + 1)
                .map_or(self.values.len(), |(_, next)| *next);
            write_string(key, self.out);
            self.out.push(b':');
            self.out
                .extend_from_slice(self.values.get(*start..end).ok_or(Refused)?);
        }
        self.out.extend_from_slice(self.close);
        Ok(())
    }
}

impl ser::SerializeMap for Object<'_> {
    type Ok = ();
    type Error = Refused;

    fn serialize_key<T: Serialize + ?Sized>(&mut self, key: &T) -> Result<(), Refused> {
        self.pending = Some(key.serialize(Key)?);
        Ok(())
    }

    fn serialize_value<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Refused> {
        let key = self.pending.take().ok_or(Refused)?;
        self.member(Cow::Owned(key), value)
    }

    fn end(self) -> Result<(), Refused> {
        self.close()
    }
}

impl ser::SerializeStruct for Object<'_> {
    type Ok = ();
    type Error = Refused;

    fn serialize_field<T: Serialize + ?Sized>(
        &mut self,
        key: &'static str,
        value: &T,
    ) -> Result<(), Refused> {
        self.member(Cow::Borrowed(key), value)
    }

    fn end(self) -> Result<(), Refused> {
        self.close()
    }
}

impl ser::SerializeStructVariant for Object<'_> {
    type Ok = ();
    type Error = Refused;

    fn serialize_field<T: Serialize + ?Sized>(
        &mut self,
        key: &'static str,
        value: &T,
    ) -> Result<(), Refused> {
        self.member(Cow::Borrowed(key), value)
    }

    fn end(self) -> Result<(), Refused> {
        self.close()
    }
}

/// The key of a map entry: a string, and nothing the tree would have to turn into one.
struct Key;

impl ser::Serializer for Key {
    type Ok = String;
    type Error = Refused;
    type SerializeSeq = Impossible<String, Refused>;
    type SerializeTuple = Impossible<String, Refused>;
    type SerializeTupleStruct = Impossible<String, Refused>;
    type SerializeTupleVariant = Impossible<String, Refused>;
    type SerializeMap = Impossible<String, Refused>;
    type SerializeStruct = Impossible<String, Refused>;
    type SerializeStructVariant = Impossible<String, Refused>;

    fn serialize_str(self, value: &str) -> Result<String, Refused> {
        Ok(value.to_owned())
    }

    fn serialize_newtype_struct<T: Serialize + ?Sized>(
        self,
        _: &'static str,
        value: &T,
    ) -> Result<String, Refused> {
        value.serialize(self)
    }

    fn serialize_bool(self, _: bool) -> Result<String, Refused> {
        Err(Refused)
    }

    fn serialize_i8(self, _: i8) -> Result<String, Refused> {
        Err(Refused)
    }

    fn serialize_i16(self, _: i16) -> Result<String, Refused> {
        Err(Refused)
    }

    fn serialize_i32(self, _: i32) -> Result<String, Refused> {
        Err(Refused)
    }

    fn serialize_i64(self, _: i64) -> Result<String, Refused> {
        Err(Refused)
    }

    fn serialize_u8(self, _: u8) -> Result<String, Refused> {
        Err(Refused)
    }

    fn serialize_u16(self, _: u16) -> Result<String, Refused> {
        Err(Refused)
    }

    fn serialize_u32(self, _: u32) -> Result<String, Refused> {
        Err(Refused)
    }

    fn serialize_u64(self, _: u64) -> Result<String, Refused> {
        Err(Refused)
    }

    fn serialize_f32(self, _: f32) -> Result<String, Refused> {
        Err(Refused)
    }

    fn serialize_f64(self, _: f64) -> Result<String, Refused> {
        Err(Refused)
    }

    fn serialize_char(self, _: char) -> Result<String, Refused> {
        Err(Refused)
    }

    fn serialize_bytes(self, _: &[u8]) -> Result<String, Refused> {
        Err(Refused)
    }

    fn serialize_none(self) -> Result<String, Refused> {
        Err(Refused)
    }

    fn serialize_some<T: Serialize + ?Sized>(self, _: &T) -> Result<String, Refused> {
        Err(Refused)
    }

    fn serialize_unit(self) -> Result<String, Refused> {
        Err(Refused)
    }

    fn serialize_unit_struct(self, _: &'static str) -> Result<String, Refused> {
        Err(Refused)
    }

    fn serialize_unit_variant(
        self,
        _: &'static str,
        _: u32,
        _: &'static str,
    ) -> Result<String, Refused> {
        Err(Refused)
    }

    fn serialize_newtype_variant<T: Serialize + ?Sized>(
        self,
        _: &'static str,
        _: u32,
        _: &'static str,
        _: &T,
    ) -> Result<String, Refused> {
        Err(Refused)
    }

    fn serialize_seq(self, _: Option<usize>) -> Result<Self::SerializeSeq, Refused> {
        Err(Refused)
    }

    fn serialize_tuple(self, _: usize) -> Result<Self::SerializeTuple, Refused> {
        Err(Refused)
    }

    fn serialize_tuple_struct(
        self,
        _: &'static str,
        _: usize,
    ) -> Result<Self::SerializeTupleStruct, Refused> {
        Err(Refused)
    }

    fn serialize_tuple_variant(
        self,
        _: &'static str,
        _: u32,
        _: &'static str,
        _: usize,
    ) -> Result<Self::SerializeTupleVariant, Refused> {
        Err(Refused)
    }

    fn serialize_map(self, _: Option<usize>) -> Result<Self::SerializeMap, Refused> {
        Err(Refused)
    }

    fn serialize_struct(self, _: &'static str, _: usize) -> Result<Self::SerializeStruct, Refused> {
        Err(Refused)
    }

    fn serialize_struct_variant(
        self,
        _: &'static str,
        _: u32,
        _: &'static str,
        _: usize,
    ) -> Result<Self::SerializeStructVariant, Refused> {
        Err(Refused)
    }
}
