//! Ranges.

table! {
    /// A range of a glyph encoding in format 1.
    #[derive(Copy)]
    pub struct Record { // Range1
        first_code: u8, // first
        left_count: u8, // nLeft
    }
}
