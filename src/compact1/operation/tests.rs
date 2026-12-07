use std::io::Cursor;

use super::{Number, Operations, Operator};
use crate::tape::{Read, Write};

macro_rules! ok(($result:expr) => ($result.unwrap()));

#[test]
fn read() {
    let mut tape = Cursor::new(vec![0x8b, 0x00, 0x8b, 0x8c, 0x8d, 0x0c, 0x1e]);
    let operations = ok!(tape.take::<Operations>());
    assert_eq!(operations, expected());
}

#[test]
fn write() {
    let mut tape = Cursor::new(vec![]);
    ok!(tape.give(&expected()));
    assert_eq!(
        tape.into_inner(),
        [0x8b, 0x00, 0x8b, 0x8c, 0x8d, 0x0c, 0x1e],
    );
}

#[test]
fn write_given() {
    use crate::walue::Write;

    let overrides = [
        (Operator::Version, vec![Number::Integer(2000)]),
        (Operator::CharacterStrings, vec![Number::Integer(-1)]),
    ];
    let mut tape = Cursor::new(vec![]);
    ok!(expected().write(&mut tape, &overrides));
    assert_eq!(
        tape.into_inner(),
        [
            0x1d, 0x00, 0x00, 0x07, 0xd0, 0x00, // Version
            0x8b, 0x8c, 0x8d, 0x0c, 0x1e, // ROS
            0x1d, 0xff, 0xff, 0xff, 0xff, 0x11, // CharStrings
        ],
    );
}

fn expected() -> Operations {
    [
        (Operator::Version, vec![Number::Integer(0)]),
        (
            Operator::RegistryOrderingSupplement,
            vec![Number::Integer(0), Number::Integer(1), Number::Integer(2)],
        ),
    ]
    .into_iter()
    .collect()
}
