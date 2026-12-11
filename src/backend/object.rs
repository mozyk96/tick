//! Shared object inputs. Each object writer maps these references to its own
//! relocation kinds and addend conventions.
use std::collections::HashMap;

pub(super) struct Reloc {
    /// Offset of the instruction word or four-byte operand in `.text`.
    pub offset: usize,
    pub target: Target,
}

pub(super) enum Target {
    Function(usize),
    Data(usize),
    Call(&'static str),
    Got(&'static str),
    DataLow(usize),
    GotLow(&'static str),
}

#[derive(Default)]
pub(super) struct Data {
    pub bytes: Vec<u8>,
    offsets: HashMap<Vec<u8>, usize>,
}

impl Data {
    pub fn intern(&mut self, bytes: &[u8]) -> usize {
        if let Some(&offset) = self.offsets.get(bytes) {
            return offset;
        }
        let offset = self.bytes.len();
        self.bytes
            .extend_from_slice(if bytes.is_empty() { &[0] } else { bytes });
        self.offsets.insert(bytes.to_vec(), offset);
        offset
    }
}
