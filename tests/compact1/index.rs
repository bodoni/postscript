mod noto_sans_jp {
    use postscript::tape::Read;

    use crate::support::{Fixture, setup, setup_font_set};

    #[test]
    fn character_strings() {
        let set = setup_font_set(Fixture::NotoSansJP);
        let tables = &set.character_strings;
        assert_eq!(tables.len(), 1);
        assert_eq!(tables[0].len(), 17810);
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
}

mod source_serif_pro {
    use crate::support::{Fixture, setup_font_set};

    #[test]
    fn character_strings() {
        let set = setup_font_set(Fixture::SourceSerifPro);
        let tables = &set.character_strings;
        assert_eq!(tables.len(), 1);
        assert_eq!(tables[0].len(), 547);
    }

    #[test]
    fn names() {
        let set = setup_font_set(Fixture::SourceSerifPro);
        let table: Vec<_> = ok!(set.names.try_into());
        assert_eq!(table.len(), 1);
        assert_eq!(&table[0], "SourceSerifPro-Regular");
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
}

#[test]
fn write() {
    use postscript::compact1::index::{
        CharacterStrings, Dictionaries, Names, Strings, Subroutines,
    };
    use postscript::compact1::{Header, Operator};
    use postscript::tape::Read;

    use crate::support::{Fixture, check, setup};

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
        let offset = match ok!(operations.get(Operator::CharacterStrings)) {
            [postscript::compact1::Number::Integer(offset)] => *offset as u64,
            _ => unreachable!(),
        };
        ok!(file.jump(position + offset));
        check(&mut file, |tape| {
            ok!(tape.take_given::<CharacterStrings, _>(2)).0
        });
    }
}
