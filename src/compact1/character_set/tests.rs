use std::io::Cursor;

use super::{Format0, Format1, Format2, Record, range};
use crate::tape::{Read, Write};

macro_rules! ok(($result:expr) => ($result.unwrap()));

#[test]
fn write() {
    let mut tape = Cursor::new(vec![]);
    ok!(tape.give(&Record::ISOAdobe));
    ok!(tape.give(&Record::Expert));
    ok!(tape.give(&Record::ExpertSubset));
    assert!(tape.into_inner().is_empty());

    let set = Format0 {
        format: 0,
        string_ids: vec![1, 2, 300],
    };
    let mut tape = Cursor::new(vec![]);
    ok!(tape.give(&set));
    assert_eq!(tape.get_ref(), &[0, 0, 1, 0, 2, 1, 44]);
    ok!(tape.jump(0));
    assert_eq!(
        ok!(tape.take_given::<Format0, _>(4)).string_ids,
        set.string_ids,
    );

    let set = Format1 {
        format: 1,
        ranges: vec![
            range::Format1 {
                first_string_id: 1,
                left_count: 2,
            },
            range::Format1 {
                first_string_id: 300,
                left_count: 0,
            },
        ],
    };
    let mut tape = Cursor::new(vec![]);
    ok!(tape.give(&set));
    assert_eq!(tape.get_ref(), &[1, 0, 1, 2, 1, 44, 0]);
    ok!(tape.jump(0));
    assert_eq!(ok!(tape.take_given::<Format1, _>(5)).ranges.len(), 2);

    let set = Format2 {
        format: 2,
        ranges: vec![range::Format2 {
            first_string_id: 1,
            left_count: 300,
        }],
    };
    let mut tape = Cursor::new(vec![]);
    ok!(tape.give(&set));
    assert_eq!(tape.get_ref(), &[2, 0, 1, 1, 44]);
    ok!(tape.jump(0));
    assert_eq!(ok!(tape.take_given::<Format2, _>(302)).ranges.len(), 1);
}
