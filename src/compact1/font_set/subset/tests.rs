use super::{character_set, remap_encoding};
use crate::compact1::{CharacterSet, Encoding, encoding};

macro_rules! ok(($result:expr) => ($result.unwrap()));

#[test]
fn character_sets() {
    match character_set(&[0, 1, 3]) {
        CharacterSet::Format0(value) => assert_eq!(value.string_ids, [1, 3]),
        _ => unreachable!(),
    }
    match character_set(&[0, 5, 6, 7, 100]) {
        CharacterSet::Format1(value) => assert_eq!(
            value
                .ranges
                .iter()
                .map(|range| (range.first_string_id, range.left_count))
                .collect::<Vec<_>>(),
            [(5, 2), (100, 0)],
        ),
        _ => unreachable!(),
    }
    match character_set(&(0..600).collect::<Vec<_>>()) {
        CharacterSet::Format2(value) => {
            assert_eq!(value.ranges.len(), 1);
            assert_eq!(value.ranges[0].left_count, 598);
        }
        _ => unreachable!(),
    }
}

#[test]
fn encodings() {
    // Glyphs one to three are encoded, and glyph one is dropped.
    let value = Encoding::Format0(encoding::Format0 {
        format: 0,
        code_count: 3,
        codes: vec![65, 66, 67],
        supplements: vec![],
    });
    match ok!(remap_encoding(&value, &[(0, 0), (2, 1), (3, 2)])) {
        Encoding::Format0(value) => assert_eq!(value.codes, [66, 67]),
        _ => unreachable!(),
    }
    // Gaps among the glyphs encoded cannot be expressed.
    assert!(remap_encoding(&value, &[(0, 0), (2, 2)]).is_err());
    // The predefined encodings stay.
    assert!(matches!(
        ok!(remap_encoding(&Encoding::Standard, &[(0, 0), (2, 1)])),
        Encoding::Standard,
    ));
}
