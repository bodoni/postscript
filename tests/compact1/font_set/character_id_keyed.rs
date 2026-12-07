#[test]
fn read() {
    use postscript::compact1::font_set::Record;
    use postscript::compact1::font_set::character_id_keyed::encoding;
    use postscript::compact1::{Number, Operator};

    use crate::support::{Fixture, setup_font_set};

    let set = setup_font_set(Fixture::NotoSansJP);
    let records = &set.records;
    let strings = &set.strings;
    assert_eq!(records.len(), 1);
    let record = match &records[0] {
        Record::CharacterIDKeyed(record) => record,
        _ => unreachable!(),
    };
    assert_eq!(ok!(strings.get(record.registry)), "Adobe");
    assert_eq!(ok!(strings.get(record.ordering)), "Identity");
    assert_eq!(record.supplement, Number::Integer(0));
    match record.encoding {
        encoding::Record::Format3(ref encoding) => {
            assert_eq!(encoding.range_count, 107);
            assert_eq!(encoding.glyph_count, 17810);
        }
        _ => unreachable!(),
    }
    assert_eq!(record.operations.len(), 18);
    let operations = operations!(
        FontName: [396],
        Private: [32, 3978751],
    );
    assert_eq!(record.operations[0], operations);
    assert_eq!(
        ok!(strings.get(ok!(
            ok!(record.operations[0].get(Operator::FontName))[0].try_into()
        ))),
        "NotoSansJP-Regular-Alphabetic",
    );
    assert_eq!(record.dictionaries.len(), 18);
    assert_eq!(
        record
            .dictionaries
            .iter()
            .filter(|record| record.operations.get(Operator::Subroutines).is_some())
            .count(),
        14,
    );
    assert_eq!(
        record
            .dictionaries
            .iter()
            .filter(|record| !record.subroutines.is_empty())
            .count(),
        14,
    );
    let operations = operations!(
        BlueValues: [-13, 13, 544, 13, 178, 12],
        OtherBlues: [-250, 21],
        StandardHorizontalWidth: [78],
        StandardVerticalWidth: [85],
        StemSnapHorizontal: [78, 33],
        StemSnapVertical: [85, 10],
        DefaultWidthX: [1000],
        Subroutines: [32],
    );
    assert_eq!(record.dictionaries[0].operations, operations);
    let operations = operations!(
        BlueValues: [-250, 0, 1350, 0],
        StandardHorizontalWidth: [78],
        StandardVerticalWidth: [61],
        LanguageGroup: [1],
        DefaultWidthX: [500],
    );
    assert_eq!(record.dictionaries[7].operations, operations);
}

#[test]
fn write() {
    use postscript::compact1::Operator;
    use postscript::compact1::font_set::character_id_keyed::encoding;
    use postscript::tape::Read;

    use crate::support::{Fixture, check, offset, setup, setup_font_set};

    let set = setup_font_set(Fixture::NotoSansJP);
    let mut file = setup(Fixture::NotoSansJP);
    let position = ok!(file.position());
    ok!(file.jump(position + offset(&set, Operator::FontDictionarySelect)));
    check(&mut file, |tape| {
        ok!(tape.take_given::<encoding::Record, _>(&set.character_strings[0]))
    });
}
