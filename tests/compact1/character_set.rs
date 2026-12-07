#[test]
fn read() {
    use postscript::compact1::CharacterSet;

    use crate::support::{Fixture, setup_font_set};

    let set = setup_font_set(Fixture::SourceSerifPro);
    let tables = &set.character_sets;
    assert_eq!(tables.len(), 1);
    match &tables[0] {
        &CharacterSet::Format1(..) => {}
        _ => unreachable!(),
    }
}

#[test]
fn write() {
    use postscript::compact1::{CharacterSet, Operator};
    use postscript::tape::Read;

    use crate::support::{Fixture, check, offset, setup, setup_font_set};

    for fixture in [
        Fixture::Hirakatana,
        Fixture::NotoSansJP,
        Fixture::SourceSerifPro,
    ] {
        let set = setup_font_set(fixture);
        let glyph_count = set.character_strings[0].object_count as usize;
        let mut file = setup(fixture);
        let position = ok!(file.position());
        ok!(file.jump(position + offset(&set, Operator::CharacterSet)));
        check(&mut file, |tape| {
            ok!(tape.take_given::<CharacterSet, _>(glyph_count))
        });
    }
}
