use std::io::Cursor;

use super::{Format0, Format1, Record, range, supplement};
use crate::tape::{Read, Write};

macro_rules! ok(($result:expr) => ($result.unwrap()));

#[test]
fn read_supplements() {
    let data = [0x80, 2, 65, 66, 1, 67, 0, 5];
    let mut tape = Cursor::new(data.to_vec());
    match ok!(tape.take::<Record>()) {
        Record::Format0(encoding) => {
            assert_eq!(encoding.format, 0x80);
            assert_eq!(encoding.codes, [65, 66]);
            assert_eq!(encoding.supplements.len(), 1);
            assert_eq!(encoding.supplements[0].code, 67);
            assert_eq!(encoding.supplements[0].string_id, 5);
            let mut tape = Cursor::new(vec![]);
            ok!(tape.give(&encoding));
            assert_eq!(tape.into_inner(), data);
        }
        _ => unreachable!(),
    }

    let data = [0x81, 1, 65, 2, 1, 70, 0, 7];
    let mut tape = Cursor::new(data.to_vec());
    match ok!(tape.take::<Record>()) {
        Record::Format1(encoding) => {
            assert_eq!(encoding.format, 0x81);
            assert_eq!(encoding.ranges.len(), 1);
            assert_eq!(encoding.supplements.len(), 1);
            assert_eq!(encoding.supplements[0].code, 70);
            assert_eq!(encoding.supplements[0].string_id, 7);
            let mut tape = Cursor::new(vec![]);
            ok!(tape.give(&encoding));
            assert_eq!(tape.into_inner(), data);
        }
        _ => unreachable!(),
    }

    let mut tape = Cursor::new(vec![2, 0]);
    assert!(tape.take::<Record>().is_err());
    let mut tape = Cursor::new(vec![0x82, 0]);
    assert!(tape.take::<Record>().is_err());
}

#[test]
fn write() {
    let mut tape = Cursor::new(vec![]);
    ok!(tape.give(&Record::Standard));
    ok!(tape.give(&Record::Expert));
    assert!(tape.into_inner().is_empty());

    let encoding = Record::Format0(Format0 {
        format: 0,
        code_count: 3,
        codes: vec![65, 66, 67],
        supplements: vec![],
    });
    let mut tape = Cursor::new(vec![]);
    ok!(tape.give(&encoding));
    assert_eq!(tape.get_ref(), &[0, 3, 65, 66, 67]);
    ok!(tape.jump(0));
    match ok!(tape.take::<Record>()) {
        Record::Format0(encoding) => assert_eq!(encoding.codes, [65, 66, 67]),
        _ => unreachable!(),
    }

    let encoding = Record::Format1(Format1 {
        format: 1,
        range_count: 1,
        ranges: vec![range::Record {
            first_code: 65,
            left_count: 2,
        }],
        supplements: vec![],
    });
    let mut tape = Cursor::new(vec![]);
    ok!(tape.give(&encoding));
    assert_eq!(tape.get_ref(), &[1, 1, 65, 2]);
    ok!(tape.jump(0));
    match ok!(tape.take::<Record>()) {
        Record::Format1(encoding) => assert_eq!(encoding.ranges.len(), 1),
        _ => unreachable!(),
    }

    // The high-order bit is set when there are supplements, regardless of the stored format.
    let encoding = Record::Format0(Format0 {
        format: 0,
        code_count: 1,
        codes: vec![65],
        supplements: vec![supplement::Record {
            code: 66,
            string_id: 3,
        }],
    });
    let mut tape = Cursor::new(vec![]);
    ok!(tape.give(&encoding));
    assert_eq!(tape.into_inner(), [0x80, 1, 65, 1, 66, 0, 3]);
}
