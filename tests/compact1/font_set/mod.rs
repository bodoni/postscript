mod character_id_keyed;
mod character_name_keyed;
mod flatten;
mod subset;

#[test]
fn write() {
    use std::io::Cursor;

    use postscript::compact1::font_set::Record;
    use postscript::compact1::{FontSet, Number, Operator};
    use postscript::tape::Read;

    use crate::support::{Fixture, bytes, setup_font_set};

    for fixture in [
        Fixture::Hirakatana,
        Fixture::NotoSansJP,
        Fixture::SourceSerifPro,
    ] {
        let set = setup_font_set(fixture);
        let data = bytes(&set);
        let other = ok!(Cursor::new(&data).take::<FontSet>());

        assert_eq!(bytes(&other), data);
        assert_eq!(bytes(&other.header), bytes(&set.header));
        assert_eq!(bytes(&other.names), bytes(&set.names));
        assert_eq!(strip(&other.operations[0]), strip(&set.operations[0]));
        assert_eq!(bytes(&other.strings), bytes(&set.strings));
        assert_eq!(bytes(&other.subroutines), bytes(&set.subroutines));
        assert_eq!(bytes(&other.encodings[0]), bytes(&set.encodings[0]));
        assert_eq!(
            bytes(&other.character_strings[0]),
            bytes(&set.character_strings[0]),
        );
        assert_eq!(
            bytes(&other.character_sets[0]),
            bytes(&set.character_sets[0]),
        );
        match (&other.records[0], &set.records[0]) {
            (Record::CharacterIDKeyed(other), Record::CharacterIDKeyed(record)) => {
                assert_eq!(other.registry, record.registry);
                assert_eq!(other.ordering, record.ordering);
                assert_eq!(other.supplement, record.supplement);
                assert_eq!(bytes(&other.encoding), bytes(&record.encoding));
                assert_eq!(other.operations.len(), record.operations.len());
                for (other, operations) in other.operations.iter().zip(record.operations.iter()) {
                    assert_eq!(strip(other), strip(operations));
                }
                assert_eq!(other.dictionaries.len(), record.dictionaries.len());
                for (other, inner) in other.dictionaries.iter().zip(record.dictionaries.iter()) {
                    assert_eq!(strip(&other.operations), strip(&inner.operations));
                    assert_eq!(bytes(&other.subroutines), bytes(&inner.subroutines));
                }
            }
            (Record::CharacterNameKeyed(other), Record::CharacterNameKeyed(record)) => {
                assert_eq!(strip(&other.operations), strip(&record.operations));
                assert_eq!(bytes(&other.subroutines), bytes(&record.subroutines));
            }
            _ => unreachable!(),
        }

        assert_eq!(
            ok!(FontSet::operations(&mut Cursor::new(&data))),
            other.operations,
        );

        // The character strings are expected to be last.
        let offset = match ok!(other.operations[0].get(Operator::CharacterStrings)) {
            [postscript::compact1::Number::Integer(offset)] => *offset as usize,
            _ => unreachable!(),
        };
        assert_eq!(
            offset + bytes(&other.character_strings[0]).len(),
            data.len(),
        );

        // The private dictionaries are expected to be followed immediately by their local
        // subroutines, if referred to, and then by the next private dictionary or the character
        // strings.
        let privates = match &other.records[0] {
            Record::CharacterIDKeyed(record) => record
                .operations
                .iter()
                .zip(record.dictionaries.iter())
                .map(|(operations, dictionary)| {
                    (operations, &dictionary.operations, &dictionary.subroutines)
                })
                .collect::<Vec<_>>(),
            Record::CharacterNameKeyed(record) => {
                vec![(
                    &other.operations[0],
                    &record.operations,
                    &record.subroutines,
                )]
            }
        };
        let mut ranges = privates
            .into_iter()
            .map(|(operations, private, subroutines)| {
                let (size, start) = match ok!(operations.get(Operator::Private)) {
                    [Number::Integer(size), Number::Integer(start)] => {
                        (*size as usize, *start as usize)
                    }
                    _ => unreachable!(),
                };
                let mut end = start + size;
                if private.contains_key(&Operator::Subroutines) {
                    end += bytes(subroutines).len();
                }
                (start, end)
            })
            .collect::<Vec<_>>();
        ranges.sort();
        ranges.push((offset, offset));
        for pair in ranges.windows(2) {
            assert_eq!(pair[0].1, pair[1].0);
        }
    }
}

fn strip(
    operations: &postscript::compact1::Operations,
) -> Vec<(
    postscript::compact1::Operator,
    Vec<postscript::compact1::Operand>,
)> {
    use postscript::compact1::Operator;

    // Exclude offsets, which are expected to change when written.
    const OFFSETS: [Operator; 7] = [
        Operator::CharacterSet,
        Operator::Encoding,
        Operator::CharacterStrings,
        Operator::Private,
        Operator::FontDictionaryArray,
        Operator::FontDictionarySelect,
        Operator::Subroutines,
    ];
    operations
        .iter()
        .filter(|(operator, _)| !OFFSETS.contains(operator))
        .map(|(operator, operands)| (operator, operands.to_vec()))
        .collect()
}
