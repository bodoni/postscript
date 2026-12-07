//! Supplements.

use crate::Result;
use crate::compact1::StringID;

table! {
    /// A supplement of a glyph encoding.
    #[derive(Copy)]
    pub struct Record { // Supplement
        code: u8,            // code
        string_id: StringID, // glyph
    }
}

pub(crate) fn read<T: crate::tape::Read>(tape: &mut T, format: u8) -> Result<Vec<Record>> {
    if format & 0x80 == 0 {
        return Ok(vec![]);
    }
    let count = tape.take::<u8>()?;
    tape.take_given(count as usize)
}

pub(crate) fn write<T: crate::tape::Write>(tape: &mut T, supplements: &[Record]) -> Result<()> {
    if supplements.is_empty() {
        return Ok(());
    }
    let count = match u8::try_from(supplements.len()) {
        Ok(count) => count,
        _ => raise!("found too many supplements in a glyph encoding"),
    };
    tape.give(&count)?;
    tape.give(supplements)
}
