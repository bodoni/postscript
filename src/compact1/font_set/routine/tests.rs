use super::{Routine, Routines, Visitor};
use crate::Result;

macro_rules! ok(($result:expr) => ($result.unwrap()));

const CALL_GLOBAL: u8 = 0x1d;
const CALL_LOCAL: u8 = 0x0a;
const END: u8 = 0x0e;
const HINT_MASK: u8 = 0x13;
const HORIZONTAL_STEM: u8 = 0x01;
const MOVE: u8 = 0x15;
const RETURN: u8 = 0x0b;

// The operand of the first subroutine out of fewer than 1240.
const FIRST: u8 = 139 - 107;

type Call = (Routine, Option<(usize, usize)>, Routine);

// The calls found as the caller, the start and the end of the operand there, if it comes right
// before the call, and the callee.
#[derive(Default)]
struct Calls(Vec<Call>);

#[test]
fn arithmetic() {
    // The operand of the call is computed by addition.
    let glyph = Routine::CharacterString(0);
    let character_strings = [vec![FIRST, 139, 0x0c, 0x0a, CALL_LOCAL, END]];
    let locals = [vec![RETURN]];
    let (supported, calls) = ok!(follow(&character_strings, &[], &locals));
    assert!(supported);
    assert_eq!(calls, [(glyph, None, Routine::Local(0, 0))]);
}

#[test]
fn composition() {
    // An accented character composed with endchar is followed as any other.
    let character_strings = [vec![139, 139, 139, 139, END]];
    let (supported, calls) = ok!(follow(&character_strings, &[], &[]));
    assert!(supported);
    assert!(calls.is_empty());
}

#[test]
fn endchar_in_subroutine() {
    let glyph = Routine::CharacterString(0);
    let character_strings = [vec![FIRST, CALL_LOCAL, FIRST, CALL_LOCAL]];
    let locals = [vec![END]];
    let (supported, calls) = ok!(follow(&character_strings, &[], &locals));
    assert!(supported);
    // What comes after the call is not looked at.
    assert_eq!(calls, [(glyph, Some((0, 1)), Routine::Local(0, 0))]);

    // Nothing is to come after the end in the subroutine itself.
    let locals = [vec![END, RETURN]];
    assert!(follow(&character_strings, &[], &locals).is_err());
}

#[test]
fn hint_mask() {
    // The stems are declared in a subroutine, three of them in total, and the mask takes one
    // byte, which would otherwise read as the end of the character string.
    let glyph = Routine::CharacterString(0);
    let character_strings = [vec![
        FIRST,
        CALL_LOCAL,
        139,
        140,
        HINT_MASK,
        END,
        FIRST,
        CALL_GLOBAL,
        END,
    ]];
    let global = [vec![RETURN]];
    let locals = [vec![139, 140, 141, 142, HORIZONTAL_STEM, RETURN]];
    let (supported, calls) = ok!(follow(&character_strings, &global, &locals));
    assert!(supported);
    assert_eq!(
        calls,
        [
            (glyph, Some((0, 1)), Routine::Local(0, 0)),
            (glyph, Some((6, 7)), Routine::Global(0)),
        ],
    );
}

#[test]
fn nesting() {
    // Each subroutine calls the next one, and the last one returns.
    let chain = |count: usize| -> Vec<Vec<u8>> {
        (0..count)
            .map(|index| {
                if index + 1 < count {
                    vec![FIRST + index as u8 + 1, CALL_GLOBAL, RETURN]
                } else {
                    vec![RETURN]
                }
            })
            .collect()
    };
    let glyph = Routine::CharacterString(0);
    let character_strings = [vec![FIRST, CALL_GLOBAL, END]];
    let (supported, calls) = ok!(follow(&character_strings, &chain(10), &[]));
    assert!(supported);
    assert_eq!(calls.len(), 10);
    assert_eq!(calls[0], (glyph, Some((0, 1)), Routine::Global(0)));
    assert_eq!(
        calls[9],
        (Routine::Global(8), Some((0, 1)), Routine::Global(9)),
    );
    assert!(follow(&character_strings, &chain(11), &[]).is_err());
}

#[test]
fn operand_of_another_routine() {
    // The operand of the call in the subroutine is pushed by the character string.
    let glyph = Routine::CharacterString(0);
    let character_strings = [vec![FIRST + 1, FIRST, CALL_LOCAL, END]];
    let locals = [vec![CALL_LOCAL, RETURN], vec![RETURN]];
    let (supported, calls) = ok!(follow(&character_strings, &[], &locals));
    assert!(supported);
    assert_eq!(
        calls,
        [
            (glyph, Some((1, 2)), Routine::Local(0, 0)),
            (Routine::Local(0, 0), None, Routine::Local(0, 1)),
        ],
    );
}

#[test]
fn out_of_range() {
    let character_strings = [vec![FIRST + 1, CALL_LOCAL, END]];
    let locals = [vec![RETURN]];
    assert!(follow(&character_strings, &[], &locals).is_err());
}

#[test]
fn return_before_end() {
    // The call after the return is not reached.
    let glyph = Routine::CharacterString(0);
    let character_strings = [vec![FIRST, CALL_LOCAL, 139, 139, MOVE, END]];
    let locals = [vec![RETURN, FIRST + 1, CALL_LOCAL], vec![RETURN]];
    let (supported, calls) = ok!(follow(&character_strings, &[], &locals));
    assert!(supported);
    assert_eq!(calls, [(glyph, Some((0, 1)), Routine::Local(0, 0))]);
}

#[test]
fn storage() {
    // A value is taken from the storage, which cannot be followed.
    let character_strings = [vec![139, 0x0c, 0x15, CALL_LOCAL, END]];
    let locals = [vec![RETURN]];
    let (supported, calls) = ok!(follow(&character_strings, &[], &locals));
    assert!(!supported);
    assert!(calls.is_empty());
}

#[test]
fn without_return() {
    // A subroutine running off its end is taken to return.
    let glyph = Routine::CharacterString(0);
    let character_strings = [vec![FIRST, CALL_LOCAL, FIRST + 1, CALL_LOCAL, END]];
    let locals = [vec![139, 139, MOVE], vec![RETURN]];
    let (supported, calls) = ok!(follow(&character_strings, &[], &locals));
    assert!(supported);
    assert_eq!(
        calls,
        [
            (glyph, Some((0, 1)), Routine::Local(0, 0)),
            (glyph, Some((2, 3)), Routine::Local(0, 1)),
        ],
    );
}

impl Visitor for Calls {
    fn call(
        &mut self,
        caller: Routine,
        operand: Option<(usize, usize)>,
        callee: Routine,
    ) -> Result<bool> {
        self.0.push((caller, operand, callee));
        Ok(true)
    }
}

// Follow the first character string with one font dictionary.
fn follow(
    character_strings: &[Vec<u8>],
    global: &[Vec<u8>],
    locals: &[Vec<u8>],
) -> Result<(bool, Vec<Call>)> {
    let routines = Routines {
        character_strings,
        global,
        locals: vec![locals],
    };
    let mut calls = Calls::default();
    let supported = routines.follow(0, 0, &mut calls)?;
    Ok((supported, calls.0))
}
