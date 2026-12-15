use std::io::Cursor;

use postscript::compact1::font_set::Record;
use postscript::compact1::font_set::character_id_keyed::encoding;
use postscript::compact1::{CharacterSet, FontSet, GlyphID, Operations, Operator, StringID};
use postscript::tape::Read;

use crate::support::{Fixture, bytes, setup_font_set};

#[test]
fn mapping() {
    let mut set = setup_font_set(Fixture::SourceSerifPro);
    assert!(set.remap([(0, 1), (1, 0)]).is_err());
    assert!(set.remap([(0, 0), (1, 0)]).is_err());
    assert!(!ok!(set.clone().remap([])));
}

#[test]
fn remap() {
    for fixture in [
        Fixture::Hirakatana,
        Fixture::NotoSansJP,
        Fixture::SourceSerifPro,
    ] {
        let set = setup_font_set(fixture);
        let count = set.character_strings[0].data.len();
        let glyph_ids = (0..count as GlyphID).step_by(3).collect::<Vec<_>>();
        for pairs in [
            glyph_ids
                .iter()
                .map(|glyph_id| (*glyph_id, *glyph_id))
                .collect::<Vec<_>>(),
            glyph_ids.iter().copied().zip(0..).collect(),
        ] {
            let mut other = set.clone();
            assert!(ok!(other.remap(pairs.iter().copied())));
            let data = bytes(&other);
            let other = ok!(Cursor::new(&data).take::<FontSet>());
            assert_eq!(bytes(&other), data);

            let other_count = pairs.last().unwrap().1 as usize + 1;
            assert_eq!(other.character_strings[0].data.len(), other_count);
            // Only the font dictionaries the glyphs kept refer to remain.
            if let Record::CharacterIDKeyed(record) = &other.records[0] {
                let used = dictionary_ids(&other, other_count)
                    .into_iter()
                    .collect::<std::collections::BTreeSet<_>>();
                assert_eq!(used, (0..record.dictionaries.len() as u8).collect());
                assert_eq!(record.operations.len(), record.dictionaries.len());
            }
            // The strings stay the same, and fewer remain.
            assert_eq!(
                describe(&other, &other.operations[0]),
                describe(&set, &set.operations[0]),
            );
            assert!(other.strings.data.len() <= set.strings.data.len());
            assert!(other.subroutines.data.len() <= set.subroutines.data.len());
            let string_ids = (string_ids(&set, count), string_ids(&other, other_count));
            let dictionaries = (dictionaries(&set), dictionaries(&other));
            let dictionary_ids = (
                dictionary_ids(&set, count),
                dictionary_ids(&other, other_count),
            );
            for glyph_id in 0..other_count {
                // The glyphs kept stay, and the others are empty.
                let original = pairs
                    .iter()
                    .find(|(_, other_glyph_id)| *other_glyph_id as usize == glyph_id)
                    .map(|(glyph_id, _)| *glyph_id as usize);
                match original {
                    Some(original) => {
                        assert_eq!(
                            program(&other, glyph_id, dictionary_ids.1[glyph_id]),
                            program(&set, original, dictionary_ids.0[original]),
                        );
                        assert_eq!(
                            name(&other, string_ids.1[glyph_id]),
                            name(&set, string_ids.0[original]),
                        );
                        assert_eq!(
                            dictionaries.1[dictionary_ids.1[glyph_id] as usize],
                            dictionaries.0[dictionary_ids.0[original] as usize],
                        );
                    }
                    _ => {
                        assert_eq!(other.character_strings[0].data[glyph_id], [14]);
                        assert_eq!(string_ids.1[glyph_id], 0);
                        assert_eq!(dictionary_ids.1[glyph_id], 0);
                    }
                }
            }
        }
    }
}

#[test]
fn seac() {
    // Glyph one composes A and acute, whose codes are 65 and 194, without and with a width.
    for code in [
        vec![0x8b, 0x8b, 0xcc, 0xf7, 0x56, 0x0e],
        vec![0x8b, 0x8b, 0x8b, 0xcc, 0xf7, 0x56, 0x0e],
    ] {
        let mut set = setup_font_set(Fixture::SourceSerifPro);
        set.character_strings[0].0.data[1] = code;
        let error = set.clone().remap([(0, 0), (1, 1), (2, 2)]).unwrap_err();
        assert!(error.to_string().contains("seac"));
        assert!(ok!(set.remap([(0, 0), (2, 1)])));
    }
}

// Describe the operations, leaving out the offsets and resolving the string identifiers.
fn describe(set: &FontSet, operations: &Operations) -> Vec<String> {
    operations
        .iter()
        .filter(|(operator, _)| {
            !matches!(
                operator,
                Operator::CharacterSet
                    | Operator::CharacterStrings
                    | Operator::Encoding
                    | Operator::FontDictionaryArray
                    | Operator::FontDictionarySelect
                    | Operator::Private
                    | Operator::Subroutines,
            )
        })
        .map(|(operator, operands)| {
            let count = match operator {
                Operator::RegistryOrderingSupplement => 2,
                Operator::Version
                | Operator::Notice
                | Operator::Copyright
                | Operator::FullName
                | Operator::FamilyName
                | Operator::Weight
                | Operator::PostScript
                | Operator::BaseFontName
                | Operator::FontName => 1,
                _ => 0,
            };
            let operands = operands
                .iter()
                .enumerate()
                .map(|(index, operand)| match index < count {
                    true => ok!(set.strings.get(ok!((*operand).try_into()))),
                    _ => format!("{operand:?}"),
                })
                .collect::<Vec<_>>();
            format!("{operator:?} {operands:?}")
        })
        .collect()
}

// Describe the font dictionaries with their private dictionaries.
fn dictionaries(set: &FontSet) -> Vec<String> {
    let Record::CharacterIDKeyed(record) = &set.records[0] else {
        return vec![String::new()];
    };
    record
        .operations
        .iter()
        .zip(record.dictionaries.iter())
        .map(|(operations, dictionary)| {
            format!(
                "{:?} {:?}",
                describe(set, operations),
                describe(set, &dictionary.operations),
            )
        })
        .collect()
}

// Return the font dictionaries of the glyphs, which are zero for fonts not keyed by character
// identifiers.
pub fn dictionary_ids(set: &FontSet, count: usize) -> Vec<u8> {
    let Record::CharacterIDKeyed(record) = &set.records[0] else {
        return vec![0; count];
    };
    match &record.encoding {
        encoding::Record::Format0(value) => value.dictionary_ids.clone(),
        encoding::Record::Format3(value) => {
            let mut values = vec![0; count];
            for (index, range) in value.ranges.iter().enumerate() {
                let end = value
                    .ranges
                    .get(index + 1)
                    .map(|range| range.first_glyph_id)
                    .unwrap_or(value.glyph_count) as usize;
                values[range.first_glyph_id as usize..end].fill(range.dictionary_id);
            }
            values
        }
    }
}

// Return the name of a glyph given its string identifier, or the character identifier itself.
fn name(set: &FontSet, value: StringID) -> String {
    match &set.records[0] {
        Record::CharacterIDKeyed(_) => value.to_string(),
        _ => ok!(set.strings.get(value)),
    }
}

// Execute the character string of a glyph, and return the operations and the width.
pub fn program(
    set: &FontSet,
    glyph_id: usize,
    dictionary_id: u8,
) -> (Vec<postscript::type2::Operation>, Option<f32>) {
    let local = match &set.records[0] {
        Record::CharacterIDKeyed(record) => {
            &record.dictionaries[dictionary_id as usize].subroutines
        }
        Record::CharacterNameKeyed(record) => &record.subroutines,
    };
    let code = &set.character_strings[0][glyph_id];
    let mut program = postscript::type2::Program::new(code, &set.subroutines, local);
    let mut operations = vec![];
    while let Some(operation) = ok!(program.next()) {
        operations.push(operation);
    }
    (operations, program.width())
}

// Return the string identifiers of the glyphs.
fn string_ids(set: &FontSet, count: usize) -> Vec<StringID> {
    let mut values = vec![0];
    match &set.character_sets[0] {
        CharacterSet::ISOAdobe => values.extend(1..count as StringID),
        CharacterSet::Format0(value) => values.extend(value.string_ids.iter().copied()),
        CharacterSet::Format1(value) => {
            for range in value.ranges.iter() {
                values.extend(
                    (0..=range.left_count as StringID).map(|index| range.first_string_id + index),
                );
            }
        }
        CharacterSet::Format2(value) => {
            for range in value.ranges.iter() {
                values.extend((0..=range.left_count).map(|index| range.first_string_id + index));
            }
        }
        _ => unreachable!(),
    }
    assert_eq!(values.len(), count);
    values
}
