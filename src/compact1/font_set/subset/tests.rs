use super::{Calls, character_set, remap_encoding};
use crate::compact1::font_set::routine::{Routine, Routines};
use crate::compact1::{CharacterSet, Encoding, encoding};

macro_rules! ok(($result:expr) => ($result.unwrap()));

#[test]
fn calls() {
    const CALL_GLOBAL: u8 = 0x1d;
    const CALL_LOCAL: u8 = 0x0a;
    const END: u8 = 0x0e;
    const RETURN: u8 = 0x0b;
    // The operand of the first subroutine out of fewer than 1240.
    const FIRST: u8 = 139 - 107;

    let follow = |calls: &mut Calls,
                  character_string: Vec<u8>,
                  global: Vec<Vec<u8>>,
                  locals: Vec<Vec<Vec<u8>>>,
                  dictionary_id: usize| {
        let routines = Routines {
            character_strings: &[character_string],
            global: &global,
            locals: locals.iter().map(|value| &value[..]).collect(),
        };
        routines.follow(0, dictionary_id, calls)
    };
    let glyph = Routine::CharacterString(0);

    let character_string = vec![FIRST, CALL_GLOBAL, END];
    let global = vec![vec![FIRST, CALL_LOCAL, RETURN]];
    let locals = vec![vec![vec![RETURN]]];
    let mut calls = Calls::default();
    let flow = follow(&mut calls, character_string, global, locals, 0);
    assert!(ok!(flow));
    assert_eq!(calls.0.len(), 2);
    assert_eq!(calls.0[&glyph][&0], (1, Routine::Global(0)));
    assert_eq!(calls.0[&Routine::Global(0)][&0], (1, Routine::Local(0, 0)));

    // The operand of the call in the subroutine is pushed by the character string.
    let character_string = vec![FIRST + 1, FIRST, CALL_LOCAL, END];
    let locals = vec![vec![vec![CALL_LOCAL, RETURN], vec![RETURN]]];
    let flow = follow(&mut Calls::default(), character_string, vec![], locals, 0);
    assert!(!ok!(flow));

    // The operand of the call is computed by addition.
    let character_string = vec![FIRST, 139, 0x0c, 0x0a, CALL_LOCAL, END];
    let locals = vec![vec![vec![RETURN]]];
    let flow = follow(&mut Calls::default(), character_string, vec![], locals, 0);
    assert!(!ok!(flow));

    // The global subroutine calls a local one, which depends on the font dictionary.
    let character_string = vec![FIRST, CALL_GLOBAL, END];
    let global = vec![vec![FIRST, CALL_LOCAL, RETURN]];
    let locals = vec![vec![vec![RETURN]], vec![vec![RETURN]]];
    let mut calls = Calls::default();
    for (dictionary_id, expected) in [true, false].into_iter().enumerate() {
        let flow = follow(
            &mut calls,
            character_string.clone(),
            global.clone(),
            locals.clone(),
            dictionary_id,
        );
        assert_eq!(ok!(flow), expected);
    }

    // An accented character composed with endchar refers to glyphs.
    let character_string = vec![139, 139, 139, 139, END];
    let flow = follow(
        &mut Calls::default(),
        character_string,
        vec![],
        vec![vec![]],
        0,
    );
    assert!(flow.is_err());
}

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
