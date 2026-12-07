mod noto_sans_jp {
    use postscript::tape::Read;

    use crate::support::{Fixture, setup};

    #[test]
    fn read() {
        use postscript::compact1::Header;

        let mut tape = setup(Fixture::NotoSansJP);
        let table = ok!(tape.take::<Header>());
        assert_eq!(table.major_version, 1);
        assert_eq!(table.minor_version, 0);
        assert_eq!(table.header_size, 4);
        assert_eq!(table.offset_size, 4);
    }
}

mod source_serif_pro {
    use crate::support::{Fixture, setup_font_set};

    #[test]
    fn read() {
        let set = setup_font_set(Fixture::SourceSerifPro);
        let table = &set.header;
        assert_eq!(table.major_version, 1);
        assert_eq!(table.minor_version, 0);
        assert_eq!(table.header_size, 4);
        assert_eq!(table.offset_size, 2);
    }
}

#[test]
fn write() {
    use postscript::compact1::Header;
    use postscript::tape::Read;

    use crate::support::{Fixture, check, setup};

    for fixture in [
        Fixture::Hirakatana,
        Fixture::NotoSansJP,
        Fixture::SourceSerifPro,
    ] {
        check(&mut setup(fixture), |tape| ok!(tape.take::<Header>()));
    }
}
