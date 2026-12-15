use std::io::Cursor;

use postscript::compact1::font_set::Record;
use postscript::compact1::{FontSet, GlyphID, Operator};
use postscript::tape::Read;

use super::subset::{dictionary_ids, program};
use crate::support::{Fixture, bytes, setup_font_set};

#[test]
fn arithmetic() {
    // Glyph one computes the operand of a call by addition.
    let mut set = setup_font_set(Fixture::SourceSerifPro);
    set.character_strings[0].0.data[1] = vec![0x8b, 0x8b, 0x0c, 0x0a, 0x0a, 0x0e];
    let mut other = set.clone();
    assert!(ok!(other.flatten()));
    assert_eq!(program(&other, 1, 0), program(&set, 1, 0));
    // The subroutines stay as they are when remapping.
    let count = set.subroutines.data.len();
    assert!(ok!(set.remap([(0, 0), (1, 1)])));
    assert_eq!(set.subroutines.data.len(), count);
}

#[test]
fn flatten() {
    for fixture in [
        Fixture::Hirakatana,
        Fixture::NotoSansJP,
        Fixture::SourceSerifPro,
    ] {
        let set = setup_font_set(fixture);
        let count = set.character_strings[0].data.len();
        let mut other = set.clone();
        assert!(ok!(other.flatten()));
        let data = bytes(&other);
        let other = ok!(Cursor::new(&data).take::<FontSet>());
        assert_eq!(bytes(&other), data);

        // No subroutines are left, and nothing refers to them.
        assert!(other.subroutines.data.is_empty());
        match &other.records[0] {
            Record::CharacterIDKeyed(record) => {
                for dictionary in record.dictionaries.iter() {
                    assert!(dictionary.subroutines.data.is_empty());
                    assert!(dictionary.operations.get(Operator::Subroutines).is_none());
                }
            }
            Record::CharacterNameKeyed(record) => {
                assert!(record.subroutines.data.is_empty());
                assert!(record.operations.get(Operator::Subroutines).is_none());
            }
        }
        // The glyphs stay the same, which would fail on any call left.
        assert_eq!(other.character_strings[0].data.len(), count);
        let dictionary_ids = dictionary_ids(&set, count);
        for (glyph_id, dictionary_id) in dictionary_ids.iter().copied().enumerate() {
            assert_eq!(
                program(&other, glyph_id, dictionary_id),
                program(&set, glyph_id, dictionary_id),
            );
        }
        // There is nothing to do the second time.
        let mut another = other.clone();
        assert!(ok!(another.flatten()));
        assert_eq!(bytes(&another), data);
    }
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
        let pairs = glyph_ids.iter().copied().zip(0..).collect::<Vec<_>>();
        let dictionary_ids = dictionary_ids(&set, count);

        // The order does not matter.
        let mut one = set.clone();
        assert!(ok!(one.remap(pairs.iter().copied())));
        assert!(ok!(one.flatten()));
        let mut other = set.clone();
        assert!(ok!(other.flatten()));
        assert!(ok!(other.remap(pairs.iter().copied())));
        assert_eq!(
            one.character_strings[0].data,
            other.character_strings[0].data,
        );
        assert_eq!(bytes(&one), bytes(&other));

        for (glyph_id, other_glyph_id) in pairs.iter().copied() {
            let glyph_id = glyph_id as usize;
            assert_eq!(
                program(&one, other_glyph_id as usize, 0).0,
                program(&set, glyph_id, dictionary_ids[glyph_id]).0,
            );
        }
    }
}

#[test]
fn seac() {
    // Glyph one composes A and acute, whose codes are 65 and 194.
    let mut set = setup_font_set(Fixture::SourceSerifPro);
    set.character_strings[0].0.data[1] = vec![0x8b, 0x8b, 0xcc, 0xf7, 0x56, 0x0e];
    let mut other = set.clone();
    assert!(ok!(other.flatten()));
    assert_eq!(
        other.character_strings[0].data[1],
        set.character_strings[0].data[1],
    );
}

#[test]
fn unsupported() {
    // Glyph one puts a value into the storage.
    let mut set = setup_font_set(Fixture::SourceSerifPro);
    set.character_strings[0].0.data[1] = vec![0x8b, 0x8b, 0x0c, 0x14, 0x0e];
    let data = bytes(&set);
    assert!(!ok!(set.flatten()));
    assert_eq!(bytes(&set), data);
}
