use crate::compact1::OffsetSize;

table! {
    /// A font-set header.
    #[derive(Copy)]
    pub struct Header { // Header
        major_version: u8,       // major
        minor_version: u8,       // minor
        header_size: u8,         // hdrSize
        offset_size: OffsetSize, // offSize
    }
}
