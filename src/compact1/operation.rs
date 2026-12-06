use std::collections::HashMap;

use crate::Result;
use crate::compact1::number::Number;

/// An operand of a dictionary operator.
pub type Operand = Number;

/// A collection of operations.
///
/// The operations are stored in the order of appearance.
#[derive(Clone, Debug, Default)]
pub struct Operations {
    operands: HashMap<Operator, Vec<Operand>>,
    operators: Vec<Operator>,
}

struct Operation(Operator, Vec<Operand>);

impl Operations {
    /// Return the operands of an operation.
    #[inline]
    pub fn get(&self, operator: Operator) -> Option<&[Operand]> {
        match self.operands.get(&operator) {
            Some(operands) => Some(operands),
            _ => operator.default(),
        }
    }

    /// Insert an operation.
    ///
    /// If the operation is already present, the operands are replaced, and the position is
    /// retained. Otherwise, the operation is appended.
    pub fn insert(&mut self, operator: Operator, operands: Vec<Operand>) -> Option<Vec<Operand>> {
        let previous = self.operands.insert(operator, operands);
        if previous.is_none() {
            self.operators.push(operator);
        }
        previous
    }

    /// Iterate over the operations in the order of appearance.
    #[inline]
    pub fn iter(&self) -> impl Iterator<Item = (Operator, &[Operand])> {
        self.operators
            .iter()
            .map(|operator| (*operator, self.operands[operator].as_slice()))
    }

    /// Remove an operation.
    pub fn remove(&mut self, operator: Operator) -> Option<Vec<Operand>> {
        let previous = self.operands.remove(&operator);
        if previous.is_some() {
            self.operators.retain(|other| *other != operator);
        }
        previous
    }

    #[doc(hidden)]
    #[inline]
    pub fn get_single(&self, operator: Operator) -> Option<Operand> {
        self.get(operator).and_then(|operands| {
            if !operands.is_empty() {
                Some(operands[0])
            } else {
                None
            }
        })
    }

    #[doc(hidden)]
    #[inline]
    pub fn get_double(&self, operator: Operator) -> Option<(Operand, Operand)> {
        self.get(operator).and_then(|operands| {
            if operands.len() > 1 {
                Some((operands[0], operands[1]))
            } else {
                None
            }
        })
    }
}

impl crate::value::Read for Operations {
    fn read<T: crate::tape::Read>(tape: &mut T) -> Result<Self> {
        use std::io::ErrorKind;

        let mut operations = Operations::default();
        loop {
            match tape.take() {
                Ok(Operation(operator, operands)) => {
                    operations.insert(operator, operands);
                }
                Err(error) => {
                    if error.kind() == ErrorKind::UnexpectedEof {
                        return Ok(operations);
                    } else {
                        return Err(error);
                    }
                }
            }
        }
    }
}

dereference! { @immutable Operations::operands => HashMap<Operator, Vec<Operand>> }

impl FromIterator<(Operator, Vec<Operand>)> for Operations {
    fn from_iter<T: IntoIterator<Item = (Operator, Vec<Operand>)>>(iterator: T) -> Self {
        let mut operations = Operations::default();
        for (operator, operands) in iterator {
            operations.insert(operator, operands);
        }
        operations
    }
}

impl PartialEq for Operations {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.iter().eq(other.iter())
    }
}

impl crate::value::Write for Operations {
    fn write<T: crate::tape::Write>(&self, tape: &mut T) -> Result<()> {
        for (operator, operands) in self.iter() {
            for operand in operands {
                tape.give(operand)?;
            }
            tape.give(&operator)?;
        }
        Ok(())
    }
}

impl crate::walue::Write<&[(Operator, Vec<Operand>)]> for Operations {
    /// Write the operations given operations to override, whose integer operands are written using
    /// the fixed five-byte encoding, so that the size of the result does not depend on the values.
    /// Those operations that are not present are appended.
    fn write<T: crate::tape::Write>(
        &self,
        tape: &mut T,
        overrides: &[(Operator, Vec<Operand>)],
    ) -> Result<()> {
        let mut pending = overrides.iter().map(|_| true).collect::<Vec<_>>();
        for (operator, operands) in self.iter() {
            match overrides.iter().position(|(other, _)| *other == operator) {
                Some(index) => {
                    pending[index] = false;
                    write_fixed(tape, &overrides[index].1)?;
                }
                _ => {
                    for operand in operands {
                        tape.give(operand)?;
                    }
                }
            }
            tape.give(&operator)?;
        }
        for (index, (operator, operands)) in overrides.iter().enumerate() {
            if pending[index] {
                write_fixed(tape, operands)?;
                tape.give(operator)?;
            }
        }
        Ok(())
    }
}

fn write_fixed<T: crate::tape::Write>(tape: &mut T, operands: &[Operand]) -> Result<()> {
    for operand in operands {
        match operand {
            Number::Integer(value) => {
                tape.give(&0x1du8)?;
                tape.give(value)?;
            }
            _ => tape.give(operand)?,
        }
    }
    Ok(())
}

impl crate::value::Write for Operator {
    fn write<T: crate::tape::Write>(&self, tape: &mut T) -> Result<()> {
        let code = self.code();
        if code > 0xff {
            tape.give(&code)
        } else {
            tape.give(&(code as u8))
        }
    }
}

impl crate::value::Read for Operation {
    fn read<T: crate::tape::Read>(tape: &mut T) -> Result<Self> {
        let mut operands = vec![];
        loop {
            match tape.peek::<u8>()? {
                0x1c | 0x1d | 0x1e | 0x20..=0xfe => operands.push(tape.take()?),
                code => {
                    let code = if code == 0x0c {
                        tape.take::<u16>()?
                    } else {
                        tape.take::<u8>()? as u16
                    };
                    return Ok(Self(Operator::from_code(code)?, operands));
                }
            }
        }
    }
}

macro_rules! default(
    ([$($operand:expr),+ $(,)?]) => ({
        const OPERANDS: &'static [Operand] = &[$($operand),+];
        Some(OPERANDS)
    });
    ([]) => (None);
);

macro_rules! operator {
    (pub $name:ident { $($code:literal => $variant:ident $default:tt,)+ }) => (
        operator! { @define pub $name { $($variant,)+ } }
        operator! { @implement pub $name { $($code => $variant $default,)+ } }
    );
    (@define pub $name:ident { $($variant:ident,)* }) => (
        /// An operator.
        #[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
        pub enum $name { $($variant,)* }
    );
    (@implement pub $name:ident { $($code:literal => $variant:ident $default:tt,)* }) => (impl $name {
        #[doc(hidden)]
        pub fn from_code(code: u16) -> Result<Self> {
            use self::$name::*;

            Ok(match code {
                $($code => $variant,)+
                code => raise!("found an unknown operator ({code})"),
            })
        }

        /// Return the code.
        pub fn code(&self) -> u16 {
            use self::$name::*;

            match *self {
                $($variant => $code,)+
            }
        }

        /// Return the default operands.
        pub fn default(&self) -> Option<&'static [Operand]> {
            use self::$name::*;

            match *self {
                $($variant => default!($default),)+
            }
        }
    });
}

operator! {
    pub Operator {
        0x00 => Version [],
        0x01 => Notice [],
        0x02 => FullName [],
        0x03 => FamilyName [],
        0x04 => Weight [],
        0x05 => FontBBox [
            Number::Integer(0),
            Number::Integer(0),
            Number::Integer(0),
            Number::Integer(0),
        ],
        0x06 => BlueValues [],
        0x07 => OtherBlues [],
        0x08 => FamilyBlues [],
        0x09 => FamilyOtherBlues [],
        0x0a => StdHW [],
        0x0b => StdVW [],
        // 0x0c => Escape,
        0x0d => UniqueID [],
        0x0e => XUID [],
        0x0f => CharSet [Number::Integer(0)],
        0x10 => Encoding [Number::Integer(0)],
        0x11 => CharStrings [],
        0x12 => Private [],
        0x13 => Subrs [],
        0x14 => DefaultWidthX [Number::Integer(0)],
        0x15 => NominalWidthX [Number::Integer(0)],
        // 0x16..=0x1b => Reserved,
        // 0x1c => ShortInt,
        // 0x1d => LongInt,
        // 0x1e => BCD,
        // 0x1f => Reserved,
        // 0x20..=0xf6 => <numbers>,
        // 0xf7..=0xfe => <numbers>,
        // 0xff => Reserved,
        0x0c00 => Copyright [],
        0x0c01 => IsFixedPitch [Number::Integer(false as i32)],
        0x0c02 => ItalicAngle [Number::Integer(0)],
        0x0c03 => UnderlinePosition [Number::Integer(-100)],
        0x0c04 => UnderlineThickness [Number::Integer(50)],
        0x0c05 => PaintType [Number::Integer(0)],
        0x0c06 => CharStringType [Number::Integer(2)],
        0x0c07 => FontMatrix [
            Number::Real(0.001),
            Number::Real(0.0),
            Number::Real(0.0),
            Number::Real(0.001),
            Number::Real(0.0),
            Number::Real(0.0),
        ],
        0x0c08 => StrokeWidth [Number::Integer(0)],
        0x0c09 => BlueScale [Number::Real(0.039625)],
        0x0c0a => BlueShift [Number::Integer(7)],
        0x0c0b => BlueFuzz [Number::Integer(1)],
        0x0c0c => StemSnapH [],
        0x0c0d => StemSnapV [],
        0x0c0e => ForceBold [Number::Integer(false as i32)],
        // 0x0c0f..=0x0c10 => Reserved,
        0x0c11 => LanguageGroup [Number::Integer(0)],
        0x0c12 => ExpansionFactor [Number::Real(0.06)],
        0x0c13 => InitialRandomSeed [Number::Integer(0)],
        0x0c14 => SyntheticBase [],
        0x0c15 => PostScript [],
        0x0c16 => BaseFontName [],
        0x0c17 => BaseFontBlend [],
        // 0x0c18..=0x0c1d => Reserved,
        0x0c1e => ROS [],
        0x0c1f => CIDFontVersion [Number::Integer(0)],
        0x0c20 => CIDFontRevision [Number::Integer(0)],
        0x0c21 => CIDFontType [Number::Integer(0)],
        0x0c22 => CIDCount [Number::Integer(8720)],
        0x0c23 => UIDBase [],
        0x0c24 => FDArray [],
        0x0c25 => FDSelect [],
        0x0c26 => FontName [],
        // 0x0c27..=0x0cff => Reserved,
    }
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::{Number, Operations, Operator};
    use crate::tape::{Read, Write};

    macro_rules! ok(($result:expr) => ($result.unwrap()));

    #[test]
    fn read() {
        let mut tape = Cursor::new(vec![0x8b, 0x00, 0x8b, 0x8c, 0x8d, 0x0c, 0x1e]);
        let operations = ok!(tape.take::<Operations>());
        assert_eq!(operations, expected());
    }

    #[test]
    fn write() {
        let mut tape = Cursor::new(vec![]);
        ok!(tape.give(&expected()));
        assert_eq!(
            tape.into_inner(),
            [0x8b, 0x00, 0x8b, 0x8c, 0x8d, 0x0c, 0x1e],
        );
    }

    #[test]
    fn write_given() {
        use crate::walue::Write;

        let overrides = [
            (Operator::Version, vec![Number::Integer(2000)]),
            (Operator::CharStrings, vec![Number::Integer(-1)]),
        ];
        let mut tape = Cursor::new(vec![]);
        ok!(expected().write(&mut tape, &overrides));
        assert_eq!(
            tape.into_inner(),
            [
                0x1d, 0x00, 0x00, 0x07, 0xd0, 0x00, // Version
                0x8b, 0x8c, 0x8d, 0x0c, 0x1e, // ROS
                0x1d, 0xff, 0xff, 0xff, 0xff, 0x11, // CharStrings
            ],
        );
    }

    fn expected() -> Operations {
        [
            (Operator::Version, vec![Number::Integer(0)]),
            (
                Operator::ROS,
                vec![Number::Integer(0), Number::Integer(1), Number::Integer(2)],
            ),
        ]
        .into_iter()
        .collect()
    }
}
