//! Ranges.

use crate::compact1::GlyphID;

table! {
    /// A range of a glyph-to-dictionary encoding in format 3.
    #[derive(Copy)]
    pub struct Record {
        first_glyph_id: GlyphID, // first
        dictionary_id: u8,       // fd
    }
}
