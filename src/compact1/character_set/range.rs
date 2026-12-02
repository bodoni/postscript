//! Ranges.

use crate::compact1::StringID;

table! {
    @write
    /// A range of a character set in format 1.
    #[derive(Copy)]
    pub Format1 {
        first_string_id (StringID), // first
        left_count      (u8      ), // nLeft
    }
}

table! {
    @write
    /// A range of a character set in format 2.
    #[derive(Copy)]
    pub Format2 {
        first_string_id (StringID), // first
        left_count      (u16     ), // nLeft
    }
}
