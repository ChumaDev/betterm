//! The byte writer and reader of the codec: fixed-width integers, length-prefixed fields and optional fields.

use crate::{ItemId, VaultError};

use super::ID_LEN;

/// Appends fixed-width and length-prefixed fields.
pub(crate) struct Writer {
    buf: Vec<u8>,
}

impl Writer {
    pub(crate) fn new() -> Self {
        Self { buf: Vec::new() }
    }

    pub(crate) fn finish(self) -> Vec<u8> {
        self.buf
    }

    pub(crate) fn raw(&mut self, bytes: &[u8]) {
        self.buf.extend_from_slice(bytes);
    }

    pub(crate) fn u8(&mut self, value: u8) {
        self.buf.push(value);
    }

    pub(crate) fn u16(&mut self, value: u16) {
        self.raw(&value.to_be_bytes());
    }

    pub(crate) fn u32(&mut self, value: u32) {
        self.raw(&value.to_be_bytes());
    }

    pub(crate) fn u64(&mut self, value: u64) {
        self.raw(&value.to_be_bytes());
    }

    /// Writes a count as u32.
    pub(crate) fn count(&mut self, len: usize) -> Result<(), VaultError> {
        self.u32(u32::try_from(len).map_err(|_| VaultError::Format)?);
        Ok(())
    }

    /// Writes a u32 length followed by the bytes.
    pub(crate) fn bytes(&mut self, bytes: &[u8]) -> Result<(), VaultError> {
        self.count(bytes.len())?;
        self.raw(bytes);
        Ok(())
    }

    pub(super) fn text(&mut self, text: &str) -> Result<(), VaultError> {
        self.bytes(text.as_bytes())
    }

    pub(super) fn opt_text(&mut self, text: Option<&str>) -> Result<(), VaultError> {
        match text {
            Some(text) => {
                self.u8(1);
                self.text(text)
            }
            None => {
                self.u8(0);
                Ok(())
            }
        }
    }

    pub(super) fn opt_id(&mut self, id: Option<ItemId>) {
        match id {
            Some(id) => {
                self.u8(1);
                self.raw(&id.0);
            }
            None => self.u8(0),
        }
    }
}

/// Reads fields in the order the writer wrote them. Every read checks the remaining length first.
pub(crate) struct Reader<'a> {
    data: &'a [u8],
}

impl<'a> Reader<'a> {
    pub(crate) fn new(data: &'a [u8]) -> Self {
        Self { data }
    }

    pub(crate) fn take(&mut self, len: usize) -> Result<&'a [u8], VaultError> {
        if len > self.data.len() {
            return Err(VaultError::Format);
        }
        let (head, tail) = self.data.split_at(len);
        self.data = tail;
        Ok(head)
    }

    pub(crate) fn array<const N: usize>(&mut self) -> Result<[u8; N], VaultError> {
        let slice = self.take(N)?;
        let mut out = [0u8; N];
        out.copy_from_slice(slice);
        Ok(out)
    }

    pub(crate) fn u8(&mut self) -> Result<u8, VaultError> {
        Ok(self.array::<1>()?[0])
    }

    pub(crate) fn u16(&mut self) -> Result<u16, VaultError> {
        Ok(u16::from_be_bytes(self.array::<2>()?))
    }

    pub(crate) fn u32(&mut self) -> Result<u32, VaultError> {
        Ok(u32::from_be_bytes(self.array::<4>()?))
    }

    pub(crate) fn u64(&mut self) -> Result<u64, VaultError> {
        Ok(u64::from_be_bytes(self.array::<8>()?))
    }

    /// Reads a u32 length and the bytes it names.
    pub(crate) fn bytes(&mut self) -> Result<&'a [u8], VaultError> {
        let len = usize::try_from(self.u32()?).map_err(|_| VaultError::Format)?;
        self.take(len)
    }

    pub(super) fn text(&mut self) -> Result<String, VaultError> {
        let raw = self.bytes()?;
        let text = std::str::from_utf8(raw).map_err(|_| VaultError::Format)?;
        Ok(text.to_owned())
    }

    pub(super) fn opt_text(&mut self) -> Result<Option<String>, VaultError> {
        match self.u8()? {
            0 => Ok(None),
            1 => Ok(Some(self.text()?)),
            _ => Err(VaultError::Format),
        }
    }

    pub(super) fn opt_id(&mut self) -> Result<Option<ItemId>, VaultError> {
        match self.u8()? {
            0 => Ok(None),
            1 => Ok(Some(ItemId(self.array::<ID_LEN>()?))),
            _ => Err(VaultError::Format),
        }
    }

    /// Fails unless every byte was read.
    pub(crate) fn finish(self) -> Result<(), VaultError> {
        if self.data.is_empty() {
            Ok(())
        } else {
            Err(VaultError::Format)
        }
    }
}
