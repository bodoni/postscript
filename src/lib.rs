//! Builder and parser of PostScript fonts.

#[macro_use(dereference, raise, table)]
extern crate bytewise;

pub mod compact1;
pub mod type1;
pub mod type2;

pub use bytewise::{Error, Result, tape, value, walue};
