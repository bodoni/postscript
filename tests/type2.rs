#[macro_use]
mod support;

macro_rules! operations(
    ($($operator:ident: [$($operand:expr),*],)*) => ({
        use postscript::type2::{Operand, Operator};
        let mut operations = vec![];
        $(operations.push((Operator::$operator, vec![$($operand as Operand),*]));)*
        operations
    });
);

mod hirakatana {
    use postscript::compact1::font_set::Record;
    use postscript::type2::Program;

    use crate::support::{Fixture, setup_font_set};

    #[test]
    fn one() {
        let set = setup_font_set(Fixture::Hirakatana);
        let code = &set.character_strings[0][10];
        let global = &set.subroutines;
        let local = match &set.records[0] {
            Record::CharacterNameKeyed(record) => &*record.subroutines,
            _ => unreachable!(),
        };
        let mut program = Program::new(code, global, local);
        let mut operations = vec![];
        while let Some(operation) = ok!(program.next()) {
            operations.push(operation);
        }
        assert_eq!(
            operations,
            operations!(
                HorizontalStem: [372.0, 57.933594],
                RelativeMoveTo: [42.0, 401.05176],
                VerticalLineTo: [-29.051758, 186.59766],
                RelativeLineTo: [186.59668, 0.0, -0.18261719, 28.88086, -0.18261719, 28.88086, -186.41504, 0.171875, -186.41406, 0.17089844],
            ),
        );
    }
}

mod program {
    use postscript::type2::{Operator, Program};

    const CALL: u8 = 0x1d;
    const END: u8 = 0x0e;
    const LINE: u8 = 0x05;
    const MOVE: u8 = 0x15;
    const RETURN: u8 = 0x0b;

    // The operand of the first subroutine out of fewer than 1240.
    const FIRST: u8 = 139 - 107;

    #[test]
    fn nesting() {
        // Each subroutine calls the next one, and the last one returns.
        let chain = |count: usize| -> Vec<Vec<u8>> {
            (0..count)
                .map(|index| {
                    if index + 1 < count {
                        vec![FIRST + index as u8 + 1, CALL, RETURN]
                    } else {
                        vec![RETURN]
                    }
                })
                .collect()
        };
        let run = |global: &[Vec<u8>]| {
            let mut program = Program::new(&[FIRST, CALL, END], global, &[]);
            while program.next()?.is_some() {}
            postscript::Result::Ok(())
        };
        ok!(run(&chain(10)));
        assert!(run(&chain(11)).is_err());
        // The subroutine calls itself.
        assert!(run(&[vec![FIRST, CALL]]).is_err());
    }

    #[test]
    fn without_return() {
        // A subroutine running off its end is taken to return.
        let global = [vec![139, 139, MOVE]];
        let mut program = Program::new(&[FIRST, CALL, 140, 141, LINE, END], &global, &[]);
        let mut operations = vec![];
        while let Some(operation) = ok!(program.next()) {
            operations.push(operation);
        }
        assert_eq!(
            operations,
            operations!(
                RelativeMoveTo: [0.0, 0.0],
                RelativeLineTo: [1.0, 2.0],
            ),
        );
        assert_eq!(operations[0].0, Operator::RelativeMoveTo);
    }
}

mod source_serif {
    use postscript::compact1::font_set::Record;
    use postscript::type2::Program;

    use crate::support::{Fixture, setup_font_set};

    #[test]
    fn all() {
        let set = setup_font_set(Fixture::SourceSerifPro);
        let global = &set.subroutines;
        let local = match &set.records[0] {
            Record::CharacterNameKeyed(record) => &*record.subroutines,
            _ => unreachable!(),
        };
        for code in set.character_strings[0].iter() {
            let mut program = Program::new(code, global, local);
            while ok!(program.next()).is_some() {}
        }
    }

    #[test]
    fn one() {
        let set = setup_font_set(Fixture::SourceSerifPro);
        let code = &set.character_strings[0][134];
        let global = &set.subroutines;
        let local = match &set.records[0] {
            Record::CharacterNameKeyed(record) => &*record.subroutines,
            _ => unreachable!(),
        };
        let mut program = Program::new(code, global, local);
        let mut operations = vec![];
        while let Some(operation) = ok!(program.next()) {
            operations.push(operation);
        }
        assert_eq!(program.width(), Some(-95.0));
        assert_eq!(
            operations,
            operations!(
                HorizontalStemHintMask: [-15, 66, -61, 52, 403, 46, 82, 63, 20, 62],
                HintMask: [],
                RelativeMoveTo: [112, 585],
                VerticalHorizontalCurveTo: [50, 20, 21, 28, 21, 16, -13, -26, 27],
                HintMask: [],
                HorizontalHorizontalCurveTo: [-29, 29, 26, -15, 31],
                HorizontalVerticalCurveTo: [53, 43, 42, 68, 10, -1, 7, -1, 7],
                HorizontalLineTo: [-34],
                VerticalHorizontalCurveTo: [-51, -21, -20, -26, -21, -18, 13, 26, -26],
                HintMask: [],
                HorizontalHorizontalCurveTo: [28, -29, -26, 15, -31],
                HorizontalVerticalCurveTo: [-53, -43, -42, -68, -7, 1, -10, 1, -6],
                RelativeMoveTo: [246, -479],
                HintMask: [],
                HorizontalHorizontalCurveTo: [-41, -58, -19, -14, -33],
                HorizontalVerticalCurveTo: [-24, -21, 7, 16, -15],
                VerticalVerticalCurveTo: [-12, 12, -8, 15, 26],
                VerticalHorizontalCurveTo: [30, 11, 39, 87, 34],
                RelativeRelativeCurveTo: [21, 8, 36, 12, 35, 10],
                HintMask: [],
                RelativeMoveTo: [159, -196],
                RelativeLineTo: [-5, -5],
                HorizontalHorizontalCurveTo: [-8, -8, -13, -9, -16],
                HorizontalVerticalCurveTo: [-22, -11, 18, 41],
                VerticalLineTo: [216],
                VerticalHorizontalCurveTo: [126, -50, 48, -105, -102, -74, -50, -76, -19],
                HorizontalHorizontalCurveTo: [-26, 3, 16, -17, 28],
                HorizontalVerticalCurveTo: [27, 18, 17, 31, 9],
                RelativeLineTo: [20, 69],
                HorizontalHorizontalCurveTo: [5, 20, 17, 1, 14],
                HorizontalVerticalCurveTo: [66, 28, -24, -97],
                VerticalLineTo: [-27],
                RelativeRelativeCurveTo: [-40, -9, -42, -13, -31, -11],
                VerticalVerticalCurveTo: [-135, -49, -31, -46, -57],
                HintMask: [],
                VerticalHorizontalCurveTo: [-83, 61, -44, 73, 59, 33, 27, 55, 55],
                HintMask: [],
                HorizontalHorizontalCurveTo: [-47, 8, 31, -30, 57],
                HorizontalVerticalCurveTo: [32, 26, 10, 42, 23],
            ),
        );
    }
}
