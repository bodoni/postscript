//! Glyph-to-dictionary encodings.

use crate::Result;
use crate::compact1::font_set::character_id_keyed::range;
use crate::compact1::index::CharacterStrings;

/// An encoding of a glyph-to-dictionary mapping.
#[derive(Clone, Debug)]
pub enum Record {
    /// Format 0.
    Format0(Format0),
    /// Format 3.
    Format3(Format3),
}

/// A glyph-to-dictionary encoding in format 0.
#[derive(Clone, Debug)]
pub struct Format0 {
    pub format: u8,              // format
    pub dictionary_ids: Vec<u8>, // fds
}

table! {
    /// A glyph-to-dictionary encoding in format 3.
    pub Format3 {
        format      (u8                ) = { 3 },       // format
        range_count (u16               ),               // nRanges
        ranges      (Vec<range::Record>) [range_count], // Range3
        glyph_count (u16               ),               // sentinel
    }
}

impl crate::value::Write for Record {
    fn write<T: crate::tape::Write>(&self, tape: &mut T) -> Result<()> {
        match self {
            Self::Format0(encoding) => tape.give(encoding),
            Self::Format3(encoding) => tape.give(encoding),
        }
    }
}

impl crate::value::Write for Format0 {
    fn write<T: crate::tape::Write>(&self, tape: &mut T) -> Result<()> {
        tape.give(&0u8)?;
        tape.give_bytes(&self.dictionary_ids)
    }
}

impl<'l> crate::walue::Read<'l> for Record {
    type Parameter = &'l CharacterStrings;

    fn read<T: crate::tape::Read>(
        tape: &mut T,
        character_strings: Self::Parameter,
    ) -> Result<Self> {
        Ok(match tape.peek::<u8>()? {
            0 => Self::Format0(tape.take_given(character_strings)?),
            3 => Self::Format3(tape.take()?),
            format => {
                raise!("found an unknown format of the glyph-to-dictionary encoding ({format})")
            }
        })
    }
}

impl<'l> crate::walue::Read<'l> for Format0 {
    type Parameter = &'l CharacterStrings;

    fn read<T: crate::tape::Read>(
        tape: &mut T,
        character_strings: Self::Parameter,
    ) -> Result<Self> {
        let format = tape.take()?;
        debug_assert_eq!(format, 0);
        Ok(Self {
            format,
            dictionary_ids: tape.take_given(character_strings.count as usize)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::{Format0, Format3, Record};
    use crate::compact1::font_set::character_id_keyed::range;
    use crate::tape::Write;

    macro_rules! ok(($result:expr) => ($result.unwrap()));

    #[test]
    fn write() {
        let encoding = Record::Format0(Format0 {
            format: 0,
            dictionary_ids: vec![0, 1, 1],
        });
        let mut tape = Cursor::new(vec![]);
        ok!(tape.give(&encoding));
        assert_eq!(tape.into_inner(), [0, 0, 1, 1]);

        let encoding = Record::Format3(Format3 {
            format: 3,
            range_count: 2,
            ranges: vec![
                range::Record {
                    first_glyph_id: 0,
                    dictionary_id: 0,
                },
                range::Record {
                    first_glyph_id: 1,
                    dictionary_id: 1,
                },
            ],
            glyph_count: 3,
        });
        let mut tape = Cursor::new(vec![]);
        ok!(tape.give(&encoding));
        assert_eq!(tape.into_inner(), [3, 0, 2, 0, 0, 0, 0, 1, 1, 0, 3]);
    }
}
