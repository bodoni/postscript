//! Character-name-keyed fonts.

use std::io::Cursor;

use crate::Result;
use crate::compact1::Operations;
use crate::compact1::index::Subroutines;

/// A character-name-keyed record in a font set.
#[derive(Clone, Debug)]
pub struct Record {
    pub operations: Operations,   // Private DICT
    pub subroutines: Subroutines, // Local Subr INDEX
}

impl crate::walue::Read<(u64, &Operations)> for Record {
    fn read<T: crate::tape::Read>(
        tape: &mut T,
        (position, top_operations): (u64, &Operations),
    ) -> Result<Self> {
        use crate::tape::Read;

        let (size, offset) = get!(@double top_operations, Private);
        let chunk: Vec<u8> = tape.jump_take_given(position, offset, size as usize)?;
        let operations = Cursor::new(chunk).take::<Operations>()?;
        let subroutines = match get!(@try @single operations, Subroutines) {
            Some(another_offset) => tape.jump_take(position, offset + another_offset)?,
            _ => Default::default(),
        };
        Ok(Self {
            operations,
            subroutines,
        })
    }
}
