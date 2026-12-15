use std::collections::BTreeMap;

use super::{Flow, Routine, Routines, State};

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

type Calls = Vec<(Routine, usize, usize, Routine)>;

#[test]
fn arithmetic() {
    // The operand of the call is computed by addition.
    let character_strings = [vec![FIRST, 139, 0x0c, 0x0a, CALL_LOCAL, END]];
    let locals = [vec![RETURN]];
    let (flow, calls) = follow(&character_strings, &[], &locals);
    assert_eq!(flow, Flow::Unsupported);
    assert!(calls.is_empty());
}

#[test]
fn endchar_in_subroutine() {
    let character_strings = [vec![FIRST, CALL_LOCAL, FIRST, CALL_LOCAL]];
    let locals = [vec![END]];
    let (flow, calls) = follow(&character_strings, &[], &locals);
    assert_eq!(flow, Flow::EndCharacter);
    // What comes after the end is not looked at.
    assert_eq!(
        calls,
        [(Routine::CharacterString(0), 0, 1, Routine::Local(0, 0))],
    );
}

#[test]
fn hint_mask() {
    // The stems are declared in a subroutine, three of them in total, and the mask takes one
    // byte, which would otherwise read as the end of the character string.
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
    let (flow, calls) = follow(&character_strings, &global, &locals);
    assert_eq!(flow, Flow::EndCharacter);
    assert_eq!(
        calls,
        [
            (Routine::CharacterString(0), 0, 1, Routine::Local(0, 0)),
            (Routine::CharacterString(0), 6, 7, Routine::Global(0)),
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
    let character_strings = [vec![FIRST, CALL_GLOBAL, END]];
    let global = chain(10);
    let (flow, calls) = follow(&character_strings, &global, &[]);
    assert_eq!(flow, Flow::EndCharacter);
    assert_eq!(calls.len(), 10);
    assert_eq!(
        calls[0],
        (Routine::CharacterString(0), 0, 1, Routine::Global(0)),
    );
    assert_eq!(calls[9], (Routine::Global(8), 0, 1, Routine::Global(9)));

    let global = chain(11);
    let mut routines = routines(&character_strings, &global, &[]);
    assert!(
        routines
            .follow(Routine::CharacterString(0), 0, &mut State::default(), 0)
            .is_err()
    );
}

#[test]
fn operand_of_another_routine() {
    // The operand of the call in the subroutine is pushed by the character string.
    let character_strings = [vec![FIRST + 1, FIRST, CALL_LOCAL, END]];
    let locals = [vec![CALL_LOCAL, RETURN], vec![RETURN]];
    let (flow, _) = follow(&character_strings, &[], &locals);
    assert_eq!(flow, Flow::Unsupported);
}

#[test]
fn out_of_range() {
    let character_strings = [vec![FIRST + 1, CALL_LOCAL, END]];
    let locals = [vec![RETURN]];
    let mut routines = routines(&character_strings, &[], &locals);
    assert!(
        routines
            .follow(Routine::CharacterString(0), 0, &mut State::default(), 0)
            .is_err()
    );
}

#[test]
fn return_before_end() {
    // The call after the return is not reached.
    let character_strings = [vec![FIRST, CALL_LOCAL, 139, 139, MOVE, END]];
    let locals = [vec![RETURN, FIRST + 1, CALL_LOCAL], vec![RETURN]];
    let (flow, calls) = follow(&character_strings, &[], &locals);
    assert_eq!(flow, Flow::EndCharacter);
    assert_eq!(
        calls,
        [(Routine::CharacterString(0), 0, 1, Routine::Local(0, 0))],
    );
}

#[test]
fn seac() {
    let character_strings = [vec![139, 139, 139, 139, END]];
    let mut routines = routines(&character_strings, &[], &[]);
    assert!(
        routines
            .follow(Routine::CharacterString(0), 0, &mut State::default(), 0)
            .is_err()
    );
}

#[test]
fn without_end() {
    // Running off the end is taken as a return.
    let character_strings = [vec![139, 139, MOVE]];
    let (flow, calls) = follow(&character_strings, &[], &[]);
    assert_eq!(flow, Flow::Return);
    assert!(calls.is_empty());
}

// Follow the first character string with one font dictionary, and return the calls found as
// the caller, the start and the end of the operand, and the callee.
fn follow(character_strings: &[Vec<u8>], global: &[Vec<u8>], locals: &[Vec<u8>]) -> (Flow, Calls) {
    let mut routines = routines(character_strings, global, locals);
    let flow = ok!(routines.follow(Routine::CharacterString(0), 0, &mut State::default(), 0));
    let calls = routines
        .calls
        .into_iter()
        .flat_map(|(caller, calls)| {
            calls
                .into_iter()
                .map(move |(start, (end, callee))| (caller, start, end, callee))
        })
        .collect();
    (flow, calls)
}

fn routines<'l>(
    character_strings: &'l [Vec<u8>],
    global: &'l [Vec<u8>],
    locals: &'l [Vec<u8>],
) -> Routines<'l> {
    Routines {
        character_strings,
        global,
        locals: vec![locals],
        calls: BTreeMap::new(),
    }
}
