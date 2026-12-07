#[cfg(test)]
mod tests;

use std::collections::HashMap;

use crate::Result;
use crate::compact1::number::Number;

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

operator! {
    pub Operator {
        0x00 => Version [], // version
        0x01 => Notice [], // Notice
        0x02 => FullName [], // FullName
        0x03 => FamilyName [], // FamilyName
        0x04 => Weight [], // Weight
        0x05 => FontBoundingBox [ // FontBBox
            Number::Integer(0),
            Number::Integer(0),
            Number::Integer(0),
            Number::Integer(0),
        ],
        0x06 => BlueValues [], // BlueValues
        0x07 => OtherBlues [], // OtherBlues
        0x08 => FamilyBlues [], // FamilyBlues
        0x09 => FamilyOtherBlues [], // FamilyOtherBlues
        0x0a => StandardHorizontalWidth [], // StdHW
        0x0b => StandardVerticalWidth [], // StdVW
        // 0x0c => Escape, // escape
        0x0d => UniqueID [], // UniqueID
        0x0e => ExtendedUniqueID [], // XUID
        0x0f => CharacterSet [Number::Integer(0)], // charset
        0x10 => Encoding [Number::Integer(0)], // Encoding
        0x11 => CharacterStrings [], // CharStrings
        0x12 => Private [], // Private
        0x13 => Subroutines [], // Subrs
        0x14 => DefaultWidthX [Number::Integer(0)], // defaultWidthX
        0x15 => NominalWidthX [Number::Integer(0)], // nominalWidthX
        // 0x16..=0x1b => Reserved,
        // 0x1c => ShortInteger, // shortint
        // 0x1d => LongInteger, // longint
        // 0x1e => BinaryCodedDecimal, // BCD
        // 0x1f => Reserved,
        // 0x20..=0xf6 => <numbers>,
        // 0xf7..=0xfe => <numbers>,
        // 0xff => Reserved,
        0x0c00 => Copyright [], // Copyright
        0x0c01 => IsFixedPitch [Number::Integer(false as i32)], // isFixedPitch
        0x0c02 => ItalicAngle [Number::Integer(0)], // ItalicAngle
        0x0c03 => UnderlinePosition [Number::Integer(-100)], // UnderlinePosition
        0x0c04 => UnderlineThickness [Number::Integer(50)], // UnderlineThickness
        0x0c05 => PaintType [Number::Integer(0)], // PaintType
        0x0c06 => CharacterStringType [Number::Integer(2)], // CharstringType
        0x0c07 => FontMatrix [ // FontMatrix
            Number::Real(0.001),
            Number::Real(0.0),
            Number::Real(0.0),
            Number::Real(0.001),
            Number::Real(0.0),
            Number::Real(0.0),
        ],
        0x0c08 => StrokeWidth [Number::Integer(0)], // StrokeWidth
        0x0c09 => BlueScale [Number::Real(0.039625)], // BlueScale
        0x0c0a => BlueShift [Number::Integer(7)], // BlueShift
        0x0c0b => BlueFuzz [Number::Integer(1)], // BlueFuzz
        0x0c0c => StemSnapHorizontal [], // StemSnapH
        0x0c0d => StemSnapVertical [], // StemSnapV
        0x0c0e => ForceBold [Number::Integer(false as i32)], // ForceBold
        // 0x0c0f..=0x0c10 => Reserved,
        0x0c11 => LanguageGroup [Number::Integer(0)], // LanguageGroup
        0x0c12 => ExpansionFactor [Number::Real(0.06)], // ExpansionFactor
        0x0c13 => InitialRandomSeed [Number::Integer(0)], // initialRandomSeed
        0x0c14 => SyntheticBase [], // SyntheticBase
        0x0c15 => PostScript [], // PostScript
        0x0c16 => BaseFontName [], // BaseFontName
        0x0c17 => BaseFontBlend [], // BaseFontBlend
        // 0x0c18..=0x0c1d => Reserved,
        0x0c1e => RegistryOrderingSupplement [], // ROS
        0x0c1f => CharacterIDFontVersion [Number::Integer(0)], // CIDFontVersion
        0x0c20 => CharacterIDFontRevision [Number::Integer(0)], // CIDFontRevision
        0x0c21 => CharacterIDFontType [Number::Integer(0)], // CIDFontType
        0x0c22 => CharacterIDCount [Number::Integer(8720)], // CIDCount
        0x0c23 => UniqueIDBase [], // UIDBase
        0x0c24 => FontDictionaryArray [], // FDArray
        0x0c25 => FontDictionarySelect [], // FDSelect
        0x0c26 => FontName [], // FontName
        // 0x0c27..=0x0cff => Reserved,
    }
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
    /// Write the operations with some of them overridden.
    ///
    /// The integer operands of the overrides take the five-byte encoding, so that the size does
    /// not depend on their values. The overrides absent from the operations are appended.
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
