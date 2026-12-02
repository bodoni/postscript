//! Ranges.

table! {
    @write
    /// A range of a glyph encoding in format 1.
    #[derive(Copy)]
    pub Record {
        first_code (u8), // first
        left_count (u8), // nLeft
    }
}
