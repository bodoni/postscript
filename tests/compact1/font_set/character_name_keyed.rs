#[test]
fn read() {
    use postscript::compact1::font_set::Record;

    use crate::support::{Fixture, setup_font_set};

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
