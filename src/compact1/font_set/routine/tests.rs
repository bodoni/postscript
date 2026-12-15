use super::{Flow, Operand, Routine, Routines, Visitor};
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

// The calls found as the caller, the routine pushing the operand, the start and the end of the
// operand there, and the callee.
#[derive(Default)]
struct Calls(Vec<(Routine, Routine, usize, usize, Routine)>);

#[test]
fn arithmetic() {
    // The operand of the call is computed by addition.
    let character_strings = [vec![FIRST, 139, 0x0c, 0x0a, CALL_LOCAL, END]];
    let locals = [vec![RETURN]];
    let (flow, calls) = ok!(follow(&character_strings, &[], &locals));
    assert_eq!(flow, Flow::Unsupported);
    assert!(calls.is_empty());
}

#[test]
fn composition() {
    // An accented character composed with endchar is followed as any other.
    let character_strings = [vec![139, 139, 139, 139, END]];
    let (flow, calls) = ok!(follow(&character_strings, &[], &[]));
    assert_eq!(flow, Flow::EndCharacter);
    assert!(calls.is_empty());
}

#[test]
fn endchar_in_subroutine() {
    let glyph = Routine::CharacterString(0);
    let character_strings = [vec![FIRST, CALL_LOCAL, FIRST, CALL_LOCAL]];
    let locals = [vec![END]];
    let (flow, calls) = ok!(follow(&character_strings, &[], &locals));
    assert_eq!(flow, Flow::EndCharacter);
    // What comes after the end is not looked at.
    assert_eq!(calls, [(glyph, glyph, 0, 1, Routine::Local(0, 0))]);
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
    let (flow, calls) = ok!(follow(&character_strings, &global, &locals));
    assert_eq!(flow, Flow::EndCharacter);
    assert_eq!(
        calls,
        [
            (glyph, glyph, 0, 1, Routine::Local(0, 0)),
            (glyph, glyph, 6, 7, Routine::Global(0)),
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
    let (flow, calls) = ok!(follow(&character_strings, &chain(10), &[]));
    assert_eq!(flow, Flow::EndCharacter);
    assert_eq!(calls.len(), 10);
    assert_eq!(calls[0], (glyph, glyph, 0, 1, Routine::Global(0)));
    assert_eq!(
        calls[9],
        (
            Routine::Global(8),
            Routine::Global(8),
            0,
            1,
            Routine::Global(9),
        ),
    );
    assert!(follow(&character_strings, &chain(11), &[]).is_err());
}

#[test]
fn operand_of_another_routine() {
    // The operand of the call in the subroutine is pushed by the character string.
    let glyph = Routine::CharacterString(0);
    let character_strings = [vec![FIRST + 1, FIRST, CALL_LOCAL, END]];
    let locals = [vec![CALL_LOCAL, RETURN], vec![RETURN]];
    let (flow, calls) = ok!(follow(&character_strings, &[], &locals));
    assert_eq!(flow, Flow::EndCharacter);
    assert_eq!(
        calls,
        [
            (glyph, glyph, 1, 2, Routine::Local(0, 0)),
            (Routine::Local(0, 0), glyph, 0, 1, Routine::Local(0, 1)),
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
    let (flow, calls) = ok!(follow(&character_strings, &[], &locals));
    assert_eq!(flow, Flow::EndCharacter);
    assert_eq!(calls, [(glyph, glyph, 0, 1, Routine::Local(0, 0))]);
}

#[test]
fn without_end() {
    // Running off the end is taken as a return.
    let character_strings = [vec![139, 139, MOVE]];
    let (flow, calls) = ok!(follow(&character_strings, &[], &[]));
    assert_eq!(flow, Flow::Return);
    assert!(calls.is_empty());
}

impl Visitor for Calls {
    fn call(&mut self, caller: Routine, operand: &Operand, callee: Routine) -> Result<bool> {
        self.0
            .push((caller, operand.routine, operand.start, operand.end, callee));
        Ok(true)
    }
}

// Follow the first character string with one font dictionary.
#[allow(clippy::type_complexity)]
fn follow(
    character_strings: &[Vec<u8>],
    global: &[Vec<u8>],
    locals: &[Vec<u8>],
) -> Result<(Flow, Vec<(Routine, Routine, usize, usize, Routine)>)> {
    let routines = Routines {
        character_strings,
        global,
        locals: vec![locals],
    };
    let mut calls = Calls::default();
    let flow = routines.follow(0, 0, &mut calls)?;
    Ok((flow, calls.0))
}
