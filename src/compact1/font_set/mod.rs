//! Font sets.

macro_rules! get(
    (@single $operations:expr, $operator:ident) => (
        match $operations.get_single(crate::compact1::Operator::$operator) {
            Some(crate::compact1::Number::Integer(value)) => value,
            Some(_) => raise!(concat!("found a malformed operation with operator ", stringify!($operator))),
            _ => raise!(concat!("found no operation with operator ", stringify!($operator))),
        }
    );
    (@try @single $operations:expr, $operator:ident) => (
        match $operations.get_single(crate::compact1::Operator::$operator) {
            Some(crate::compact1::Number::Integer(value)) => Some(value),
            Some(_) => raise!(concat!("found a malformed operation with operator ", stringify!($operator))),
            _ => None,
        }
    );
    (@double $operations:expr, $operator:ident) => (
        match $operations.get_double(crate::compact1::Operator::$operator) {
            Some((crate::compact1::Number::Integer(value0), crate::compact1::Number::Integer(value1))) => (value0, value1),
            Some(_) => raise!(concat!("found a malformed operation with operator ", stringify!($operator))),
            _ => raise!(concat!("found no operation with operator ", stringify!($operator))),
        }
    );
);

pub mod character_id_keyed;
pub mod character_name_keyed;

use crate::Result;
use crate::compact1::index::{CharacterStrings, Dictionaries, Names, Strings, Subroutines};
use crate::compact1::{CharacterSet, Encoding, Header, Operand, Operations, Operator};

/// A font set.
#[derive(Clone, Debug)]
pub struct FontSet {
    pub header: Header,
    pub names: Names,
    pub operations: Vec<Operations>,
    pub strings: Strings,
    pub subroutines: Subroutines,
    pub encodings: Vec<Encoding>,
    pub character_strings: Vec<CharacterStrings>,
    pub character_sets: Vec<CharacterSet>,
    pub records: Vec<Record>,
}

/// A record in a font set.
#[derive(Clone, Debug)]
pub enum Record {
    CharacterIDKeyed(character_id_keyed::Record),
    CharacterNameKeyed(character_name_keyed::Record),
}

impl FontSet {
    /// Count the number of records.
    pub fn count<T: crate::tape::Read>(tape: &mut T) -> Result<usize> {
        let position = tape.position()?;
        let header = tape.take::<Header>()?;
        let count: u16 = jump_take!(@unwrap tape, position, header.header_size);
        Ok(count as usize)
    }

    /// Read the operations of the top dictionaries without reading anything else.
    pub fn operations<T: crate::tape::Read>(tape: &mut T) -> Result<Vec<Operations>> {
        let position = tape.position()?;
        let header = tape.take::<Header>()?;
        let _: Names = jump_take!(@unwrap tape, position, header.header_size);
        (&tape.take::<Dictionaries>()?).try_into()
    }
}

impl crate::value::Read for FontSet {
    fn read<T: crate::tape::Read>(tape: &mut T) -> Result<Self> {
        let position = tape.position()?;
        let header = tape.take::<Header>()?;
        let names: Names = jump_take!(@unwrap tape, position, header.header_size);
        let operations: Vec<_> = (&tape.take::<Dictionaries>()?).try_into()?;
        let strings = tape.take::<Strings>()?;
        let subroutines = tape.take::<Subroutines>()?;
        let mut encodings = vec![];
        let mut character_sets = vec![];
        let mut character_strings: Vec<CharacterStrings> = vec![];
        let mut records = vec![];
        for (i, operations) in operations.iter().enumerate() {
            character_strings.push(jump_take_given!(
                @unwrap
                tape,
                position,
                get!(@single operations, CharStrings),
                get!(@single operations, CharStringType)
            ));
            character_sets.push(match get!(@single operations, CharSet) {
                0 => CharacterSet::ISOAdobe,
                1 => CharacterSet::Expert,
                2 => CharacterSet::ExpertSubset,
                offset => jump_take_given!(
                    @unwrap
                    tape,
                    position,
                    offset,
                    character_strings[i].count as usize
                ),
            });
            encodings.push(match get!(@single operations, Encoding) {
                0 => Encoding::Standard,
                1 => Encoding::Expert,
                offset => jump_take!(@unwrap tape, position, offset),
            });
            records.push(tape.take_given((position, operations, &character_strings[i]))?);
        }
        Ok(Self {
            header,
            names,
            operations,
            strings,
            subroutines,
            encodings,
            character_strings,
            character_sets,
            records,
        })
    }
}

impl crate::value::Write for FontSet {
    /// Write the font set.
    ///
    /// The structures are written in the order given in the standard, except for the character
    /// strings, which are written last. Offsets in dictionaries are written using the fixed
    /// five-byte encoding. Only font sets with a single font are supported.
    fn write<T: crate::tape::Write>(&self, tape: &mut T) -> Result<()> {
        use crate::compact1::index::Index;
        use crate::walue;

        #[derive(Default)]
        struct Offsets {
            character_set: i32,
            encoding: i32,
            dictionary_encoding: i32,
            dictionaries: i32,
            privates: Vec<i32>,
            character_strings: i32,
        }

        if self.operations.len() != 1
            || self.encodings.len() != 1
            || self.character_strings.len() != 1
            || self.character_sets.len() != 1
            || self.records.len() != 1
        {
            raise!("found a font set with a number of fonts other than one");
        }

        let names = self.names.to_bytes()?;
        let strings = self.strings.to_bytes()?;
        let subroutines = self.subroutines.to_bytes()?;
        let character_set = self.character_sets[0].to_bytes()?;
        let encoding = self.encodings[0].to_bytes()?;
        let character_strings = self.character_strings[0].to_bytes()?;

        // The private dictionaries are written with their local subroutines immediately after,
        // so the offset to the latter equals the size of the former.
        let mut privates = vec![];
        let mut private_subroutines = vec![];
        match &self.records[0] {
            Record::CharacterIDKeyed(record) => {
                for dictionary in record.dictionaries.iter() {
                    privates.push(serialize(&dictionary.operations, &dictionary.subroutines)?);
                    private_subroutines.push(dictionary.subroutines.to_bytes()?);
                }
            }
            Record::CharacterNameKeyed(record) => {
                privates.push(serialize(&record.operations, &record.subroutines)?);
                private_subroutines.push(record.subroutines.to_bytes()?);
            }
        }

        // The sizes of the top and font dictionaries do not depend on the offsets, so they are
        // computed with placeholders first.
        let top_overrides = |offsets: &Offsets| -> Vec<(Operator, Vec<Operand>)> {
            let mut overrides = vec![];
            if !character_set.is_empty() {
                overrides.push((Operator::CharSet, vec![offsets.character_set.into()]));
            }
            if !encoding.is_empty() {
                overrides.push((Operator::Encoding, vec![offsets.encoding.into()]));
            }
            overrides.push((
                Operator::CharStrings,
                vec![offsets.character_strings.into()],
            ));
            match &self.records[0] {
                Record::CharacterIDKeyed(_) => {
                    overrides.push((Operator::FDSelect, vec![offsets.dictionary_encoding.into()]));
                    overrides.push((Operator::FDArray, vec![offsets.dictionaries.into()]));
                }
                Record::CharacterNameKeyed(_) => {
                    overrides.push((
                        Operator::Private,
                        vec![
                            (privates[0].len() as i32).into(),
                            offsets.privates[0].into(),
                        ],
                    ));
                }
            }
            overrides
        };
        let serialize_top = |offsets: &Offsets| -> Result<Vec<u8>> {
            let top = walue::Write::to_bytes(&self.operations[0], &top_overrides(offsets))?;
            Index {
                count: 1,
                offset_size: 0,
                offsets: vec![],
                data: vec![top],
            }
            .to_bytes()
        };
        let serialize_dictionaries = |offsets: &Offsets| -> Result<(Vec<u8>, Vec<u8>)> {
            match &self.records[0] {
                Record::CharacterIDKeyed(record) => {
                    let mut data = vec![];
                    for (i, operations) in record.operations.iter().enumerate() {
                        let overrides = [(
                            Operator::Private,
                            vec![
                                (privates[i].len() as i32).into(),
                                offsets.privates[i].into(),
                            ],
                        )];
                        data.push(walue::Write::to_bytes(operations, &overrides)?);
                    }
                    let dictionaries = Index {
                        count: data.len() as u16,
                        offset_size: 0,
                        offsets: vec![],
                        data,
                    }
                    .to_bytes()?;
                    Ok((record.encoding.to_bytes()?, dictionaries))
                }
                _ => Ok((vec![], vec![])),
            }
        };

        let placeholders = Offsets {
            privates: vec![0; privates.len()],
            ..Default::default()
        };
        let top_size = serialize_top(&placeholders)?.len();
        let (dictionary_encoding, dictionaries) = serialize_dictionaries(&placeholders)?;

        let mut offsets = Offsets::default();
        let mut position = self.header.header_size as i32;
        position += names.len() as i32;
        position += top_size as i32;
        position += strings.len() as i32;
        position += subroutines.len() as i32;
        offsets.encoding = position;
        position += encoding.len() as i32;
        offsets.character_set = position;
        position += character_set.len() as i32;
        offsets.dictionary_encoding = position;
        position += dictionary_encoding.len() as i32;
        offsets.dictionaries = position;
        position += dictionaries.len() as i32;
        for (private, subroutines) in privates.iter().zip(private_subroutines.iter()) {
            offsets.privates.push(position);
            position += private.len() as i32;
            position += subroutines.len() as i32;
        }
        offsets.character_strings = position;

        tape.give(&self.header)?;
        tape.give_bytes(&names)?;
        tape.give_bytes(&serialize_top(&offsets)?)?;
        tape.give_bytes(&strings)?;
        tape.give_bytes(&subroutines)?;
        tape.give_bytes(&encoding)?;
        tape.give_bytes(&character_set)?;
        let (dictionary_encoding, dictionaries) = serialize_dictionaries(&offsets)?;
        tape.give_bytes(&dictionary_encoding)?;
        tape.give_bytes(&dictionaries)?;
        for (private, subroutines) in privates.iter().zip(private_subroutines.iter()) {
            tape.give_bytes(private)?;
            tape.give_bytes(subroutines)?;
        }
        tape.give_bytes(&character_strings)?;
        Ok(())
    }
}

impl<'l> crate::walue::Read<'l> for Record {
    type Parameter = (u64, &'l Operations, &'l CharacterStrings);

    fn read<T: crate::tape::Read>(
        tape: &mut T,
        (position, operations, character_strings): Self::Parameter,
    ) -> Result<Self> {
        if operations.contains_key(&Operator::ROS) {
            Ok(Record::CharacterIDKeyed(tape.take_given((
                position,
                operations,
                character_strings,
            ))?))
        } else {
            Ok(Record::CharacterNameKeyed(
                tape.take_given((position, operations))?,
            ))
        }
    }
}

fn serialize(operations: &Operations, subroutines: &Subroutines) -> Result<Vec<u8>> {
    use crate::walue::Write;

    if operations.contains_key(&Operator::Subrs) || !subroutines.is_empty() {
        let size = operations
            .to_bytes(&[(Operator::Subrs, vec![0.into()])])?
            .len();
        operations.to_bytes(&[(Operator::Subrs, vec![(size as i32).into()])])
    } else {
        crate::value::Write::to_bytes(operations)
    }
}
