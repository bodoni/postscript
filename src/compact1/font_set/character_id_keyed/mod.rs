//! Character-ID-keyed fonts.

pub mod dictionary;
pub mod encoding;
pub mod range;

use crate::Result;
use crate::compact1::index::{CharacterStrings, Dictionaries};
use crate::compact1::{Number, Operations, Operator, StringID};

/// A character-ID-keyed record in a font set.
#[derive(Clone, Debug)]
pub struct Record {
    pub registry: StringID,          // Registry
    pub ordering: StringID,          // Ordering
    pub supplement: Number,          // Supplement
    pub encoding: encoding::Record,  // FDSelect
    pub operations: Vec<Operations>, // Font DICT INDEX

    pub dictionaries: Vec<dictionary::Record>,
}

impl crate::walue::Read<(u64, &Operations, &CharacterStrings)> for Record {
    fn read<T: crate::tape::Read>(
        tape: &mut T,
        (position, top_operations, character_strings): (u64, &Operations, &CharacterStrings),
    ) -> Result<Self> {
        let operands = match top_operations.get(Operator::RegistryOrderingSupplement) {
            Some(operands) if operands.len() == 3 => operands,
            _ => raise!("found a malformed character-ID-keyed record"),
        };
        let offset = get!(@single top_operations, FontDictionarySelect);
        let encoding = tape.jump_take_given(position, offset, character_strings)?;
        let offset = get!(@single top_operations, FontDictionaryArray);
        let operations: Dictionaries = tape.jump_take(position, offset)?;
        let operations: Vec<_> = (&operations).try_into()?;
        let mut dictionaries = vec![];
        for top_operations in operations.iter() {
            dictionaries.push(tape.take_given((position, top_operations))?);
        }
        Ok(Self {
            registry: operands[0].try_into()?,
            ordering: operands[1].try_into()?,
            supplement: operands[2],
            encoding,
            operations,
            dictionaries,
        })
    }
}
