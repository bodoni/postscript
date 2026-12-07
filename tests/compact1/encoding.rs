#[test]
fn read() {
    use postscript::compact1::Encoding;

    use crate::support::{Fixture, setup_font_set};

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
fn write() {
    use postscript::compact1::{Encoding, Operator};

    use crate::support::{Fixture, check, offset, setup, setup_font_set};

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
