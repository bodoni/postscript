//! Ranges.

use crate::compact1::StringID;

table! {
    /// A range of a character set in format 1.
    #[derive(Copy)]
    pub struct Format1 { // Range1
        first_string_id: StringID, // first
        left_count: u8,            // nLeft
    }
}

table! {
    /// A range of a character set in format 2.
    #[derive(Copy)]
    pub struct Format2 { // Range2
        first_string_id: StringID, // first
        left_count: u16,           // nLeft
    }
}
