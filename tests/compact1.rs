#[macro_use]
mod support;

macro_rules! operations(
    ($($operator:ident: [$($operand:expr),*],)*) => ({
        use postscript::compact1::{Operations, Operator};
        vec![$((Operator::$operator, vec![$($operand.into()),*]),)*].into_iter().collect::<Operations>()
    });
);

mod noto_sans_direct {
    use postscript::tape::Read;

    use crate::support::{Fixture, setup};

    #[test]
    fn header() {
        use postscript::compact1::Header;

        let mut tape = setup(Fixture::NotoSansJP);
        let table = ok!(tape.take::<Header>());
        assert_eq!(table.major_version, 1);
        assert_eq!(table.minor_version, 0);
        assert_eq!(table.header_size, 4);
        assert_eq!(table.offset_size, 4);
    }

    #[test]
    fn names() {
        use postscript::compact1::Header;
        use postscript::compact1::index::Names;

        let mut tape = setup(Fixture::NotoSansJP);
        let position = ok!(tape.position());
        let table = ok!(tape.take::<Header>());
        ok!(tape.jump(position + table.header_size as u64));
        let table: Vec<_> = ok!(ok!(tape.take::<Names>()).try_into());
        assert_eq!(table.len(), 1);
        assert_eq!(&table[0], "NotoSansJP-Regular");
    }

    #[test]
    fn operations() {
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
            ROS: [394, 395, 0],
            Notice: [391],
            FullName: [392],
            FamilyName: [393],
            Weight: [388],
            UnderlinePosition: [-150],
            FontBBox: [-1002, -1048, 2928, 1808],
            CIDFontVersion: [2.002],
            CIDCount: [65529],
            CharSet: [7068],
            CharStrings: [43287],
            FDSelect: [42687],
            FDArray: [43013],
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

mod noto_sans_indirect {
    use crate::support::{Fixture, setup_font_set};

    #[test]
    fn character_strings() {
        let set = setup_font_set(Fixture::NotoSansJP);
        let tables = &set.character_strings;
        assert_eq!(tables.len(), 1);
        assert_eq!(tables[0].len(), 17810);
    }

    #[test]
    fn records() {
        use postscript::compact1::font_set::Record;
        use postscript::compact1::font_set::character_id_keyed::encoding;
        use postscript::compact1::{Number, Operator};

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
                .filter(|record| record.operations.get(Operator::Subrs).is_some())
                .count(),
            14,
        );
        assert_eq!(
            record
                .dictionaries
                .iter()
                .filter(|record| record.subroutines.len() > 0)
                .count(),
            14,
        );
        let operations = operations!(
            BlueValues: [-13, 13, 544, 13, 178, 12],
            OtherBlues: [-250, 21],
            StdHW: [78],
            StdVW: [85],
            StemSnapH: [78, 33],
            StemSnapV: [85, 10],
            DefaultWidthX: [1000],
            Subrs: [32],
        );
        assert_eq!(record.dictionaries[0].operations, operations);
        let operations = operations!(
            BlueValues: [-250, 0, 1350, 0],
            StdHW: [78],
            StdVW: [61],
            LanguageGroup: [1],
            DefaultWidthX: [500],
        );
        assert_eq!(record.dictionaries[7].operations, operations);
    }
}

mod remap {
    use std::io::Cursor;

    use postscript::compact1::font_set::Record;
    use postscript::compact1::font_set::character_id_keyed::encoding;
    use postscript::compact1::{CharacterSet, FontSet, GlyphID, Operations, Operator, StringID};
    use postscript::tape::{Read, Write};

    use crate::support::{Fixture, setup_font_set};

    #[test]
    fn font_set() {
        for fixture in [
            Fixture::Hirakatana,
            Fixture::NotoSansJP,
            Fixture::SourceSerifPro,
        ] {
            let set = setup_font_set(fixture);
            let count = set.character_strings[0].data.len();
            let glyph_ids = (0..count as GlyphID).step_by(3).collect::<Vec<_>>();
            for pairs in [
                glyph_ids
                    .iter()
                    .map(|glyph_id| (*glyph_id, *glyph_id))
                    .collect::<Vec<_>>(),
                glyph_ids.iter().copied().zip(0..).collect(),
            ] {
                let mut other = set.clone();
                assert!(ok!(other.remap(pairs.iter().copied())));
                let data = bytes(&other);
                let other = ok!(Cursor::new(&data).take::<FontSet>());
                assert_eq!(bytes(&other), data);

                let other_count = pairs.last().unwrap().1 as usize + 1;
                assert_eq!(other.character_strings[0].data.len(), other_count);
                // Only the font dictionaries the glyphs kept refer to remain.
                if let Record::CharacterIDKeyed(record) = &other.records[0] {
                    let used = dictionary_ids(&other, other_count)
                        .into_iter()
                        .collect::<std::collections::BTreeSet<_>>();
                    assert_eq!(used, (0..record.dictionaries.len() as u8).collect());
                    assert_eq!(record.operations.len(), record.dictionaries.len());
                }
                // The strings stay the same, and fewer remain.
                assert_eq!(
                    describe(&other, &other.operations[0]),
                    describe(&set, &set.operations[0]),
                );
                assert!(other.strings.data.len() <= set.strings.data.len());
                assert!(other.subroutines.data.len() <= set.subroutines.data.len());
                let string_ids = (string_ids(&set, count), string_ids(&other, other_count));
                let dictionaries = (dictionaries(&set), dictionaries(&other));
                let dictionary_ids = (
                    dictionary_ids(&set, count),
                    dictionary_ids(&other, other_count),
                );
                for glyph_id in 0..other_count {
                    // The glyphs kept stay, and the others are empty.
                    let original = pairs
                        .iter()
                        .find(|(_, other_glyph_id)| *other_glyph_id as usize == glyph_id)
                        .map(|(glyph_id, _)| *glyph_id as usize);
                    match original {
                        Some(original) => {
                            assert_eq!(
                                program(&other, glyph_id, dictionary_ids.1[glyph_id]),
                                program(&set, original, dictionary_ids.0[original]),
                            );
                            assert_eq!(
                                name(&other, string_ids.1[glyph_id]),
                                name(&set, string_ids.0[original]),
                            );
                            assert_eq!(
                                dictionaries.1[dictionary_ids.1[glyph_id] as usize],
                                dictionaries.0[dictionary_ids.0[original] as usize],
                            );
                        }
                        _ => {
                            assert_eq!(other.character_strings[0].data[glyph_id], [14]);
                            assert_eq!(string_ids.1[glyph_id], 0);
                            assert_eq!(dictionary_ids.1[glyph_id], 0);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn mapping() {
        let mut set = setup_font_set(Fixture::SourceSerifPro);
        assert!(set.remap([(0, 1), (1, 0)]).is_err());
        assert!(set.remap([(0, 0), (1, 0)]).is_err());
        assert!(!ok!(set.clone().remap([])));
    }

    fn bytes<T: postscript::value::Write>(value: &T) -> Vec<u8> {
        let mut cursor = Cursor::new(vec![]);
        ok!(cursor.give(value));
        cursor.into_inner()
    }

    // Describe the operations, leaving out the offsets and resolving the string identifiers.
    fn describe(set: &FontSet, operations: &Operations) -> Vec<String> {
        operations
            .iter()
            .filter(|(operator, _)| {
                !matches!(
                    operator,
                    Operator::CharSet
                        | Operator::CharStrings
                        | Operator::Encoding
                        | Operator::FDArray
                        | Operator::FDSelect
                        | Operator::Private
                        | Operator::Subrs,
                )
            })
            .map(|(operator, operands)| {
                let count = match operator {
                    Operator::ROS => 2,
                    Operator::Version
                    | Operator::Notice
                    | Operator::Copyright
                    | Operator::FullName
                    | Operator::FamilyName
                    | Operator::Weight
                    | Operator::PostScript
                    | Operator::BaseFontName
                    | Operator::FontName => 1,
                    _ => 0,
                };
                let operands = operands
                    .iter()
                    .enumerate()
                    .map(|(index, operand)| match index < count {
                        true => ok!(set.strings.get(ok!((*operand).try_into()))),
                        _ => format!("{operand:?}"),
                    })
                    .collect::<Vec<_>>();
                format!("{operator:?} {operands:?}")
            })
            .collect()
    }

    // Describe the font dictionaries with their private dictionaries.
    fn dictionaries(set: &FontSet) -> Vec<String> {
        let Record::CharacterIDKeyed(record) = &set.records[0] else {
            return vec![String::new()];
        };
        record
            .operations
            .iter()
            .zip(record.dictionaries.iter())
            .map(|(operations, dictionary)| {
                format!(
                    "{:?} {:?}",
                    describe(set, operations),
                    describe(set, &dictionary.operations),
                )
            })
            .collect()
    }

    // Return the font dictionaries of the glyphs, which are zero for fonts not keyed by character
    // identifiers.
    fn dictionary_ids(set: &FontSet, count: usize) -> Vec<u8> {
        let Record::CharacterIDKeyed(record) = &set.records[0] else {
            return vec![0; count];
        };
        match &record.encoding {
            encoding::Record::Format0(value) => value.dictionary_ids.clone(),
            encoding::Record::Format3(value) => {
                let mut values = vec![0; count];
                for (index, range) in value.ranges.iter().enumerate() {
                    let end = value
                        .ranges
                        .get(index + 1)
                        .map(|range| range.first_glyph_id)
                        .unwrap_or(value.glyph_count) as usize;
                    values[range.first_glyph_id as usize..end].fill(range.dictionary_id);
                }
                values
            }
        }
    }

    // Return the name of a glyph given its string identifier, or the character identifier itself.
    fn name(set: &FontSet, value: StringID) -> String {
        match &set.records[0] {
            Record::CharacterIDKeyed(_) => value.to_string(),
            _ => ok!(set.strings.get(value)),
        }
    }

    // Execute the character string of a glyph, and return the operations and the width.
    fn program(
        set: &FontSet,
        glyph_id: usize,
        dictionary_id: u8,
    ) -> (Vec<postscript::type2::Operation>, Option<f32>) {
        let local = match &set.records[0] {
            Record::CharacterIDKeyed(record) => {
                &record.dictionaries[dictionary_id as usize].subroutines
            }
            Record::CharacterNameKeyed(record) => &record.subroutines,
        };
        let code = &set.character_strings[0][glyph_id];
        let mut program = postscript::type2::Program::new(code, &set.subroutines, local);
        let mut operations = vec![];
        while let Some(operation) = ok!(program.next()) {
            operations.push(operation);
        }
        (operations, program.width())
    }

    // Return the string identifiers of the glyphs.
    fn string_ids(set: &FontSet, count: usize) -> Vec<StringID> {
        let mut values = vec![0];
        match &set.character_sets[0] {
            CharacterSet::ISOAdobe => values.extend(1..count as StringID),
            CharacterSet::Format0(value) => values.extend(value.string_ids.iter().copied()),
            CharacterSet::Format1(value) => {
                for range in value.ranges.iter() {
                    values.extend(
                        (0..=range.left_count as StringID)
                            .map(|index| range.first_string_id + index),
                    );
                }
            }
            CharacterSet::Format2(value) => {
                for range in value.ranges.iter() {
                    values
                        .extend((0..=range.left_count).map(|index| range.first_string_id + index));
                }
            }
            _ => unreachable!(),
        }
        assert_eq!(values.len(), count);
        values
    }
}

mod source_serif {
    use crate::support::{Fixture, setup_font_set};

    #[test]
    fn header() {
        let set = setup_font_set(Fixture::SourceSerifPro);
        let table = &set.header;
        assert_eq!(table.major_version, 1);
        assert_eq!(table.minor_version, 0);
        assert_eq!(table.header_size, 4);
        assert_eq!(table.offset_size, 2);
    }

    #[test]
    fn names() {
        let set = setup_font_set(Fixture::SourceSerifPro);
        let table: Vec<_> = ok!(set.names.try_into());
        assert_eq!(table.len(), 1);
        assert_eq!(&table[0], "SourceSerifPro-Regular");
    }

    #[test]
    fn operations() {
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
            FontBBox: [-178, -335, 1138, 918],
            CharSet: [8340],
            CharStrings: [8917],
            Private: [65, 33671],
        );
        assert_eq!(table[0], operations);
    }

    #[test]
    fn strings() {
        let set = setup_font_set(Fixture::SourceSerifPro);
        let table = &set.strings;
        assert_eq!(table.len(), 322);
        assert_eq!(ok!(table.get(0)), ".notdef");
        assert_eq!(ok!(table.get(175)), "Aring");
        assert_eq!(ok!(table.get(500)), "nine.tosf");
    }

    #[test]
    fn subroutines() {
        let set = setup_font_set(Fixture::SourceSerifPro);
        let table = &set.subroutines;
        assert_eq!(table.len(), 181);
    }

    #[test]
    fn character_strings() {
        let set = setup_font_set(Fixture::SourceSerifPro);
        let tables = &set.character_strings;
        assert_eq!(tables.len(), 1);
        assert_eq!(tables[0].len(), 547);
    }

    #[test]
    fn character_sets() {
        use postscript::compact1::CharacterSet;

        let set = setup_font_set(Fixture::SourceSerifPro);
        let tables = &set.character_sets;
        assert_eq!(tables.len(), 1);
        match &tables[0] {
            &CharacterSet::Format1(..) => {}
            _ => unreachable!(),
        }
    }

    #[test]
    fn encodings() {
        use postscript::compact1::Encoding;

        let set = setup_font_set(Fixture::SourceSerifPro);
        let encodings = &set.encodings;
        let strings = &set.strings;
        assert_eq!(encodings.len(), 1);
        match &encodings[0] {
            encoding @ &Encoding::Standard => {
                assert_eq!(ok!(strings.get(ok!(encoding.get(0)))), ".notdef");
                assert_eq!(ok!(strings.get(ok!(encoding.get(42)))), "asterisk");
            }
            _ => unreachable!(),
        }
    }

    #[test]
    fn records() {
        use postscript::compact1::font_set::Record;

        let set = setup_font_set(Fixture::SourceSerifPro);
        let tables = &set.records;
        assert_eq!(tables.len(), 1);
        let operations = operations!(
            BlueValues: [-20, 20, 473, 18, 34, 15, 104, 15, 10, 20, 40, 20],
            OtherBlues: [-249, 10],
            FamilyBlues: [-20, 20, 473, 18, 34, 15, 104, 15, 10, 20, 40, 20],
            FamilyOtherBlues: [-249, 10],
            BlueScale: [0.0375],
            BlueFuzz: [0],
            StdHW: [41],
            StdVW: [85],
            StemSnapH: [41, 15],
            StemSnapV: [85, 10],
            DefaultWidthX: [370],
            NominalWidthX: [604],
            Subrs: [65],
        );
        match &tables[0] {
            Record::CharacterNameKeyed(record) => {
                assert_eq!(record.operations, operations);
                assert_eq!(record.subroutines.len(), 180);
            }
            _ => unreachable!(),
        }
    }
}

mod write {
    use std::io::Cursor;

    use postscript::compact1::font_set::Record;
    use postscript::compact1::index::Dictionaries;
    use postscript::compact1::{FontSet, Header, Operations};
    use postscript::tape::{Read, Write};

    use crate::support::{Fixture, setup, setup_font_set};

    #[test]
    fn character_sets() {
        use postscript::compact1::{CharacterSet, Operator};

        for fixture in [
            Fixture::Hirakatana,
            Fixture::NotoSansJP,
            Fixture::SourceSerifPro,
        ] {
            let set = setup_font_set(fixture);
            let glyph_count = set.character_strings[0].object_count as usize;
            let mut file = setup(fixture);
            let position = ok!(file.position());
            ok!(file.jump(position + offset(&set, Operator::CharSet)));
            check(&mut file, |tape| {
                ok!(tape.take_given::<CharacterSet, _>(glyph_count))
            });
        }
    }

    #[test]
    fn dictionary_encodings() {
        use postscript::compact1::Operator;
        use postscript::compact1::font_set::character_id_keyed::encoding;

        let set = setup_font_set(Fixture::NotoSansJP);
        let mut file = setup(Fixture::NotoSansJP);
        let position = ok!(file.position());
        ok!(file.jump(position + offset(&set, Operator::FDSelect)));
        check(&mut file, |tape| {
            ok!(tape.take_given::<encoding::Record, _>(&set.character_strings[0]))
        });
    }

    #[test]
    fn encodings() {
        use postscript::compact1::{Encoding, Operator};

        // All fixtures use the standard encoding, which is not stored.
        for fixture in [
            Fixture::Hirakatana,
            Fixture::NotoSansJP,
            Fixture::SourceSerifPro,
        ] {
            let set = setup_font_set(fixture);
            assert_eq!(offset(&set, Operator::Encoding), 0);
            check(&mut setup(fixture), |_| Encoding::Standard);
        }
    }

    #[test]
    fn font_set() {
        use postscript::compact1::Operator;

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
                    for (other, operations) in other.operations.iter().zip(record.operations.iter())
                    {
                        assert_eq!(strip(other), strip(operations));
                    }
                    assert_eq!(other.dictionaries.len(), record.dictionaries.len());
                    for (other, inner) in other.dictionaries.iter().zip(record.dictionaries.iter())
                    {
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

    #[test]
    fn header() {
        for fixture in [
            Fixture::Hirakatana,
            Fixture::NotoSansJP,
            Fixture::SourceSerifPro,
        ] {
            check(&mut setup(fixture), |tape| ok!(tape.take::<Header>()));
        }
    }

    #[test]
    fn indices() {
        use postscript::compact1::Operator;
        use postscript::compact1::index::{CharacterStrings, Names, Strings, Subroutines};

        for fixture in [
            Fixture::Hirakatana,
            Fixture::NotoSansJP,
            Fixture::SourceSerifPro,
        ] {
            let mut file = setup(fixture);
            let position = ok!(file.position());
            let header = ok!(file.take::<Header>());
            ok!(file.jump(position + header.header_size as u64));
            check(&mut file, |tape| ok!(tape.take::<Names>()).0);
            let dictionaries = check(&mut file, |tape| ok!(tape.take::<Dictionaries>()).0);
            check(&mut file, |tape| ok!(tape.take::<Strings>()).0);
            check(&mut file, |tape| ok!(tape.take::<Subroutines>()).0);
            let operations = ok!(Dictionaries(dictionaries).get(0));
            let offset = match ok!(operations.get(Operator::CharStrings)) {
                [postscript::compact1::Number::Integer(offset)] => *offset as u64,
                _ => unreachable!(),
            };
            ok!(file.jump(position + offset));
            check(&mut file, |tape| {
                ok!(tape.take_given::<CharacterStrings, _>(2)).0
            });
        }
    }

    #[test]
    fn operations() {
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
    fn operations_given() {
        use postscript::compact1::Operator;
        use postscript::walue::Write;

        // Offsets are expected to be encoded using the fixed five-byte encoding, and the rest using
        // the shortest encoding. The other fixtures deviate: NotoSansJP encodes string identifiers
        // using three bytes and reals with trailing digits, and SourceSerifPro encodes some offsets
        // using three bytes.
        const OFFSETS: [Operator; 6] = [
            Operator::CharSet,
            Operator::Encoding,
            Operator::CharStrings,
            Operator::Private,
            Operator::FDArray,
            Operator::FDSelect,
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

    fn bytes<T: postscript::value::Write>(value: &T) -> Vec<u8> {
        let mut cursor = Cursor::new(vec![]);
        ok!(cursor.give(value));
        cursor.into_inner()
    }

    fn check<T, U, F>(tape: &mut T, read: F) -> U
    where
        T: Read,
        U: postscript::value::Write,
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

    fn collect(set: &FontSet) -> Vec<&Operations> {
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

    fn offset(set: &FontSet, operator: postscript::compact1::Operator) -> u64 {
        match ok!(set.operations[0].get(operator)) {
            [postscript::compact1::Number::Integer(offset)] => *offset as u64,
            _ => unreachable!(),
        }
    }

    fn strip(
        operations: &Operations,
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
}
