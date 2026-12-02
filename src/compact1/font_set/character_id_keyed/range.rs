//! Ranges.

use crate::compact1::GlyphID;

table! {
    @write
    /// A range of a glyph-to-dictionary encoding in format 3.
    #[derive(Copy)]
    pub Record {
        first_glyph_id (GlyphID), // first
        dictionary_id  (u8     ), // fd
    }
}
