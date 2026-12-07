mod character_id_keyed;
mod character_name_keyed;
mod subset;

#[test]
fn write() {
    use std::io::Cursor;

    use postscript::compact1::font_set::Record;
    use postscript::compact1::{FontSet, Operator};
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
        let offset = match ok!(other.operations[0].get(Operator::CharStrings)) {
            [postscript::compact1::Number::Integer(offset)] => *offset as usize,
            _ => unreachable!(),
        };
        assert_eq!(
            offset + bytes(&other.character_strings[0]).len(),
            data.len(),
        );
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
        Operator::CharSet,
        Operator::Encoding,
        Operator::CharStrings,
        Operator::Private,
        Operator::FDArray,
        Operator::FDSelect,
        Operator::Subrs,
    ];
    operations
        .iter()
        .filter(|(operator, _)| !OFFSETS.contains(operator))
        .map(|(operator, operands)| (operator, operands.to_vec()))
        .collect()
}
