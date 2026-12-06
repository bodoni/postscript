use std::io::Cursor;

use super::Index;
use crate::tape::{Read, Write};

macro_rules! ok(($result:expr) => ($result.unwrap()));

#[test]
fn write() {
    let mut tape = Cursor::new(vec![]);
    ok!(tape.give(&build(vec![])));
    assert_eq!(tape.into_inner(), [0, 0]);

    let mut tape = Cursor::new(vec![]);
    ok!(tape.give(&build(vec![vec![1, 2], vec![], vec![3]])));
    assert_eq!(tape.into_inner(), [0, 3, 1, 1, 3, 3, 4, 1, 2, 3]);

    let mut index = build(vec![vec![1, 2], vec![], vec![3]]);
    index.offset_size = 2;
    let mut tape = Cursor::new(vec![]);
    ok!(tape.give(&index));
    assert_eq!(
        tape.into_inner(),
        [0, 3, 2, 0, 1, 0, 3, 0, 3, 0, 4, 1, 2, 3],
    );

    for size in [254, 255, 65534, 65535, 16777214, 16777215] {
        let index = build(vec![vec![0; size]]);
        let mut tape = Cursor::new(vec![]);
        ok!(tape.give(&index));
        let offset_size = tape.get_ref()[2];
        let expected = match size + 1 {
            0..=0xff => 1,
            0x100..=0xffff => 2,
            0x10000..=0xffffff => 3,
            _ => 4,
        };
        assert_eq!(offset_size, expected);
        ok!(tape.jump(0));
        assert_eq!(ok!(tape.take::<Index>()).data, index.data);
    }
}

fn build(data: Vec<Vec<u8>>) -> Index {
    Index {
        object_count: data.len() as u16,
        offset_size: 0,
        offsets: vec![],
        data,
    }
}
