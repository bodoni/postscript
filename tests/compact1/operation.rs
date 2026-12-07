mod noto_sans_jp {
    use postscript::tape::Read;

    use crate::support::{Fixture, setup};

    #[test]
    fn read() {
        use postscript::compact1::Header;
        use postscript::compact1::index::{Dictionaries, Names};

        let mut tape = setup(Fixture::NotoSansJP);
        let position = ok!(tape.position());
        let table = ok!(tape.take::<Header>());
        ok!(tape.jump(position + table.header_size as u64));
        let _ = ok!(tape.take::<Names>());
        let table: Vec<_> = ok!((&ok!(tape.take::<Dictionaries>())).try_into());
        assert_eq!(table.len(), 1);
        let operations = operations!(
            RegistryOrderingSupplement: [394, 395, 0],
            Notice: [391],
            FullName: [392],
            FamilyName: [393],
            Weight: [388],
            UnderlinePosition: [-150],
            FontBoundingBox: [-1002, -1048, 2928, 1808],
            CharacterIDFontVersion: [2.002],
            CharacterIDCount: [65529],
            CharacterSet: [7068],
            CharacterStrings: [43287],
            FontDictionarySelect: [42687],
            FontDictionaryArray: [43013],
        );
        assert_eq!(table[0], operations);
        assert_eq!(
            ok!(postscript::compact1::FontSet::operations(&mut setup(
                Fixture::NotoSansJP
            ))),
            table,
        );
    }
}

mod source_serif_pro {
    use crate::support::{Fixture, setup_font_set};

    #[test]
    fn read() {
        let set = setup_font_set(Fixture::SourceSerifPro);
        let table = &set.operations;
        assert_eq!(table.len(), 1);
        let operations = operations!(
            Version: [709],
            Notice: [710],
            Copyright: [711],
            FullName: [712],
            FamilyName: [712],
            Weight: [388],
            FontBoundingBox: [-178, -335, 1138, 918],
            CharacterSet: [8340],
            CharacterStrings: [8917],
            Private: [65, 33671],
        );
        assert_eq!(table[0], operations);
    }
}

#[test]
fn write() {
    use std::io::Cursor;

    use postscript::compact1::Operations;
    use postscript::tape::{Read, Write};

    use crate::support::{Fixture, setup_font_set};

    for fixture in [
        Fixture::Hirakatana,
        Fixture::NotoSansJP,
        Fixture::SourceSerifPro,
    ] {
        let set = setup_font_set(fixture);
        for operations in collect(&set) {
            let mut tape = Cursor::new(vec![]);
            ok!(tape.give(operations));
            ok!(tape.jump(0));
            assert_eq!(ok!(tape.take::<Operations>()), *operations);
        }
    }
}

#[test]
fn write_given() {
    use std::io::Cursor;

    use postscript::compact1::index::Dictionaries;
    use postscript::compact1::{Header, Operator};
    use postscript::tape::Read;
    use postscript::walue::Write;

    use crate::support::{Fixture, setup};

    // Offsets are to take the five-byte encoding and the rest the shortest one. The other fixtures
    // deviate: NotoSansJP encodes string identifiers in three bytes and reals with trailing
    // digits, and SourceSerifPro encodes some offsets in three bytes.
    const OFFSETS: [Operator; 6] = [
        Operator::CharacterSet,
        Operator::Encoding,
        Operator::CharacterStrings,
        Operator::Private,
        Operator::FontDictionaryArray,
        Operator::FontDictionarySelect,
    ];
    for fixture in [Fixture::Hirakatana] {
        let mut file = setup(fixture);
        let position = ok!(file.position());
        let header = ok!(file.take::<Header>());
        ok!(file.jump(position + header.header_size as u64));
        let _ = ok!(file.take::<postscript::compact1::index::Names>());
        let dictionaries = ok!(file.take::<Dictionaries>());
        for (index, data) in dictionaries.iter().enumerate() {
            let operations = ok!(dictionaries.get(index));
            let overrides = OFFSETS
                .iter()
                .filter(|operator| operations.contains_key(operator))
                .map(|operator| (*operator, ok!(operations.get(*operator)).to_vec()))
                .collect::<Vec<_>>();
            let mut tape = Cursor::new(vec![]);
            ok!(operations.write(&mut tape, &overrides));
            assert_eq!(tape.into_inner(), *data);
        }
    }
}

fn collect(set: &postscript::compact1::FontSet) -> Vec<&postscript::compact1::Operations> {
    use postscript::compact1::font_set::Record;

    let mut values = set.operations.iter().collect::<Vec<_>>();
    for record in set.records.iter() {
        match record {
            Record::CharacterIDKeyed(record) => {
                values.extend(record.operations.iter());
                values.extend(record.dictionaries.iter().map(|record| &record.operations));
            }
            Record::CharacterNameKeyed(record) => values.push(&record.operations),
        }
    }
    values
}
