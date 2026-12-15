use super::expand;
use crate::compact1::font_set::routine::Routines;

macro_rules! ok(($result:expr) => ($result.unwrap()));

const CALL_GLOBAL: u8 = 0x1d;
const CALL_LOCAL: u8 = 0x0a;
const END: u8 = 0x0e;
const HINT_MASK: u8 = 0x13;
const HORIZONTAL_STEM: u8 = 0x01;
const LINE: u8 = 0x05;
const MOVE: u8 = 0x15;
const RETURN: u8 = 0x0b;

// The operand of the first subroutine out of fewer than 1240.
const FIRST: u8 = 139 - 107;

#[test]
fn arithmetic() {
    // The operand of the call is computed by addition, and it is dropped instead of the call.
    let character_strings = [vec![FIRST, 139, 0x0c, 0x0a, CALL_LOCAL, END]];
    let locals = [vec![140, 141, LINE, RETURN]];
    assert_eq!(
        ok!(run(&character_strings, &[], &[&locals])),
        [FIRST, 139, 0x0c, 0x0a, 0x0c, 0x12, 140, 141, LINE, END],
    );
}

#[test]
fn endchar_in_subroutine() {
    // What follows the call is dropped.
    let character_strings = [vec![139, 139, MOVE, FIRST, CALL_LOCAL, 140, 141, LINE, END]];
    let locals = [vec![142, 143, LINE, END]];
    assert_eq!(
        ok!(run(&character_strings, &[], &[&locals])),
        [139, 139, MOVE, 142, 143, LINE, END],
    );
}

#[test]
fn font_dictionaries() {
    // The global subroutine calls a local one, which depends on the font dictionary.
    let character_strings = [vec![FIRST, CALL_GLOBAL, END]];
    let global = [vec![FIRST, CALL_LOCAL, RETURN]];
    let locals: [&[Vec<u8>]; 2] = [&[vec![140, 141, LINE, RETURN]], &[vec![142, 143, LINE]]];
    let routines = Routines {
        character_strings: &character_strings,
        global: &global,
        locals: locals.to_vec(),
    };
    assert_eq!(ok!(ok!(expand(&routines, 0, 0))), [140, 141, LINE, END]);
    assert_eq!(ok!(ok!(expand(&routines, 0, 1))), [142, 143, LINE, END]);
}

#[test]
fn hint_mask() {
    // The stems are declared in a subroutine, three of them in total, and the mask takes one
    // byte, which would otherwise read as the end of the character string.
    let character_strings = [vec![FIRST, CALL_LOCAL, 139, 140, HINT_MASK, END, END]];
    let locals = [vec![139, 140, 141, 142, HORIZONTAL_STEM, RETURN]];
    assert_eq!(
        ok!(run(&character_strings, &[], &[&locals])),
        [
            139,
            140,
            141,
            142,
            HORIZONTAL_STEM,
            139,
            140,
            HINT_MASK,
            END,
            END
        ],
    );
}

#[test]
fn nesting() {
    // The second call has its operand, which is -107, in three bytes.
    let character_strings = [vec![
        139,
        139,
        MOVE,
        FIRST,
        CALL_GLOBAL,
        144,
        145,
        LINE,
        END,
    ]];
    let global = [
        vec![140, 141, LINE, 0x1c, 0xff, 0x95, CALL_LOCAL, RETURN],
        vec![RETURN],
    ];
    let locals = [vec![142, 143, LINE, FIRST + 1, CALL_GLOBAL]];
    assert_eq!(
        ok!(run(&character_strings, &global, &[&locals])),
        [
            139, 139, MOVE, 140, 141, LINE, 142, 143, LINE, 144, 145, LINE, END
        ],
    );
}

#[test]
fn nothing_to_do() {
    let character_strings = [vec![139, 139, MOVE, 140, 141, LINE, END]];
    assert_eq!(
        ok!(run(&character_strings, &[], &[&[]])),
        character_strings[0],
    );
}

#[test]
fn operand_of_another_routine() {
    // The operand of the call in the second subroutine is pushed by the character string, and
    // that of the call in the first one stays between the two until used.
    let character_strings = [vec![140, FIRST + 2, FIRST, CALL_LOCAL, 141, LINE, END]];
    let locals = [
        vec![FIRST + 1, CALL_LOCAL, RETURN],
        vec![CALL_LOCAL, RETURN],
        vec![RETURN],
    ];
    assert_eq!(
        ok!(run(&character_strings, &[], &[&locals])),
        [140, 141, LINE, END],
    );
}

#[test]
fn return_before_end() {
    let character_strings = [vec![FIRST, CALL_LOCAL, END]];
    let locals = [vec![140, 141, LINE, RETURN, 142, 143, LINE]];
    assert_eq!(
        ok!(run(&character_strings, &[], &[&locals])),
        [140, 141, LINE, END],
    );
}

#[test]
fn storage() {
    // A value is put into the storage.
    let character_strings = [vec![139, 139, 0x0c, 0x14, END]];
    assert_eq!(run(&character_strings, &[], &[&[]]), None);
}

#[test]
fn too_long() {
    let mut subroutine = [139, 139, LINE].repeat(20000);
    subroutine.push(RETURN);
    let locals = [subroutine];
    let character_strings = [vec![FIRST, CALL_LOCAL, END]];
    assert_eq!(ok!(run(&character_strings, &[], &[&locals])).len(), 60001);
    let character_strings = [vec![FIRST, CALL_LOCAL, FIRST, CALL_LOCAL, END]];
    assert_eq!(run(&character_strings, &[], &[&locals]), None);
}

// Expand the first character string with the first font dictionary.
fn run(
    character_strings: &[Vec<u8>],
    global: &[Vec<u8>],
    locals: &[&[Vec<u8>]],
) -> Option<Vec<u8>> {
    let routines = Routines {
        character_strings,
        global,
        locals: locals.to_vec(),
    };
    ok!(expand(&routines, 0, 0))
}
