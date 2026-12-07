#![allow(dead_code)]

use std::fs::File;
use std::io::{Cursor, Seek, SeekFrom};
use std::path::PathBuf;

use postscript::compact1::FontSet;
use postscript::tape::{Read as TapeRead, Write as TapeWrite};
use postscript::value::{Read, Write};

macro_rules! ok(($result:expr) => ($result.unwrap()));

#[derive(Clone, Copy)]
pub enum Fixture {
    Hirakatana,
    NotoSansJP,
    SourceSerifPro,
}

impl Fixture {
    pub fn path(&self) -> PathBuf {
        let file_name = match *self {
            Fixture::Hirakatana => "Hirakatana-Regular.otf",
            Fixture::NotoSansJP => "NotoSansJP-Regular.otf",
            Fixture::SourceSerifPro => "SourceSerifPro-Regular.otf",
        };
        PathBuf::from("tests").join("fixtures").join(file_name)
    }

    pub fn offset(&self) -> u64 {
        match *self {
            Fixture::Hirakatana => 1524,
            Fixture::NotoSansJP => 337316,
            Fixture::SourceSerifPro => 17732,
        }
    }
}

pub fn bytes<T: Write>(value: &T) -> Vec<u8> {
    let mut cursor = Cursor::new(vec![]);
    ok!(cursor.give(value));
    cursor.into_inner()
}

// Read a value, and check that writing it gives the same bytes.
pub fn check<T, U, F>(tape: &mut T, read: F) -> U
where
    T: TapeRead,
    U: Write,
    F: FnOnce(&mut T) -> U,
{
    let start = ok!(tape.position());
    let value = read(tape);
    let end = ok!(tape.position());
    ok!(tape.jump(start));
    let data = ok!(tape.take_bytes((end - start) as usize));
    let mut cursor = Cursor::new(vec![]);
    ok!(cursor.give(&value));
    assert_eq!(cursor.into_inner(), data);
    value
}

pub fn offset(set: &FontSet, operator: postscript::compact1::Operator) -> u64 {
    match ok!(set.operations[0].get(operator)) {
        [postscript::compact1::Number::Integer(offset)] => *offset as u64,
        _ => unreachable!(),
    }
}

pub fn setup(fixture: Fixture) -> File {
    let mut file = ok!(File::open(fixture.path()));
    ok!(file.seek(SeekFrom::Start(fixture.offset())));
    file
}

pub fn setup_font_set(fixture: Fixture) -> FontSet {
    let mut file = ok!(File::open(fixture.path()));
    ok!(file.seek(SeekFrom::Start(fixture.offset())));
    let count = ok!(FontSet::count(&mut file));
    ok!(file.seek(SeekFrom::Start(fixture.offset())));
    let table = ok!(FontSet::read(&mut file));
    assert_eq!(table.operations.len(), count);
    table
}
