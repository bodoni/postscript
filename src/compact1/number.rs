use crate::Result;

macro_rules! reject(() => (raise!("found a malformed number")));

/// An integer or real number.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Number {
    /// An integer number.
    Integer(i32),
    /// A real number.
    Real(f32),
}

impl From<f32> for Number {
    #[inline]
    fn from(value: f32) -> Self {
        Number::Real(value)
    }
}

impl From<i32> for Number {
    #[inline]
    fn from(value: i32) -> Self {
        Number::Integer(value)
    }
}

impl crate::value::Read for Number {
    fn read<T: crate::tape::Read>(tape: &mut T) -> Result<Self> {
        let first = tape.take::<u8>()?;
        Ok(match first {
            0x20..=0xf6 => Number::Integer(first as i32 - 139),
            0xf7..=0xfa => {
                Number::Integer((first as i32 - 247) * 256 + tape.take::<u8>()? as i32 + 108)
            }
            0xfb..=0xfe => {
                Number::Integer(-(first as i32 - 251) * 256 - tape.take::<u8>()? as i32 - 108)
            }
            0x1c => Number::Integer(tape.take::<u16>()? as i16 as i32),
            0x1d => Number::Integer(tape.take::<u32>()? as i32),
            0x1e => Number::Real(parse(tape)?),
            _ => reject!(),
        })
    }
}

impl crate::value::Write for Number {
    fn write<T: crate::tape::Write>(&self, tape: &mut T) -> Result<()> {
        match *self {
            Number::Integer(value) => match value {
                -107..=107 => tape.give(&((value + 139) as u8)),
                108..=1131 => {
                    let value = value - 108;
                    tape.give_bytes(&[(value >> 8) as u8 + 247, value as u8])
                }
                -1131..=-108 => {
                    let value = -value - 108;
                    tape.give_bytes(&[(value >> 8) as u8 + 251, value as u8])
                }
                -32768..=32767 => {
                    tape.give(&0x1cu8)?;
                    tape.give(&(value as i16))
                }
                _ => {
                    tape.give(&0x1du8)?;
                    tape.give(&value)
                }
            },
            Number::Real(value) => {
                tape.give(&0x1eu8)?;
                tape.give_bytes(&build(value)?)
            }
        }
    }
}

fn build(value: f32) -> Result<Vec<u8>> {
    if !value.is_finite() {
        reject!();
    }
    let decimal = value.to_string();
    let scientific = format!("{value:e}");
    let string = if scientific.len() < decimal.len() {
        scientific
    } else {
        decimal
    };
    let mut nibbles = Vec::with_capacity(string.len() + 1);
    let mut characters = string.bytes().peekable();
    while let Some(character) = characters.next() {
        nibbles.push(match character {
            b'0'..=b'9' => character - b'0',
            b'.' => 0x0a,
            b'e' => match characters.peek() {
                Some(b'-') => {
                    characters.next();
                    0x0c
                }
                _ => 0x0b,
            },
            b'-' => 0x0e,
            _ => reject!(),
        });
    }
    nibbles.push(0x0f);
    if nibbles.len() % 2 != 0 {
        nibbles.push(0x0f);
    }
    Ok(nibbles
        .chunks(2)
        .map(|pair| (pair[0] << 4) | pair[1])
        .collect())
}

fn parse<T: crate::tape::Read>(tape: &mut T) -> Result<f32> {
    let mut buffer = String::new();
    let mut byte = 0;
    let mut high = true;
    loop {
        let nibble = match high {
            true => {
                byte = tape.take::<u8>()?;
                byte >> 4
            }
            false => byte & 0x0f,
        };
        high = !high;
        match nibble {
            0..=9 => buffer.push((b'0' + nibble) as char),
            0x0a => buffer.push('.'),
            0x0b => buffer.push('e'),
            0x0c => buffer.push_str("e-"),
            0x0e => buffer.push('-'),
            0x0f => break,
            _ => reject!(),
        }
    }
    match buffer.parse() {
        Ok(value) => Ok(value),
        _ => reject!(),
    }
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::Number;
    use crate::tape::{Read, Write};

    macro_rules! ok(($result:expr) => ($result.unwrap()));

    #[test]
    fn read_integer() {
        macro_rules! read(
            ($tape:expr) => (
                match ok!($tape.take()) {
                    Number::Integer(value) => value,
                    _ => unreachable!(),
                }
            )
        );

        let mut tape = Cursor::new(vec![0x8b]);
        assert_eq!(read!(tape), 0);

        let mut tape = Cursor::new(vec![0xef]);
        assert_eq!(read!(tape), 100);

        let mut tape = Cursor::new(vec![0x27]);
        assert_eq!(read!(tape), -100);

        let mut tape = Cursor::new(vec![0xfa, 0x7c]);
        assert_eq!(read!(tape), 1000);

        let mut tape = Cursor::new(vec![0xfe, 0x7c]);
        assert_eq!(read!(tape), -1000);

        let mut tape = Cursor::new(vec![0x1c, 0x27, 0x10]);
        assert_eq!(read!(tape), 10000);

        let mut tape = Cursor::new(vec![0x1c, 0xd8, 0xf0]);
        assert_eq!(read!(tape), -10000);

        let mut tape = Cursor::new(vec![0x1d, 0x00, 0x01, 0x86, 0xa0]);
        assert_eq!(read!(tape), 100000);

        let mut tape = Cursor::new(vec![0x1d, 0xff, 0xfe, 0x79, 0x60]);
        assert_eq!(read!(tape), -100000);
    }

    #[test]
    fn read_real() {
        macro_rules! read(
            ($tape:expr) => (
                match ok!($tape.take()) {
                    Number::Real(value) => value,
                    _ => unreachable!(),
                }
            )
        );

        let mut tape = Cursor::new(vec![0x1e, 0xe2, 0xa2, 0x5f, 0x0f]);
        assert!((read!(tape) + 2.25).abs() < 1e-14);

        let mut tape = Cursor::new(vec![0x1e, 0x0a, 0x14, 0x05, 0x41, 0xc3, 0xff, 0x0f]);
        assert!((read!(tape) - 0.140541e-3).abs() < 1e-14);
    }

    #[test]
    fn write_integer() {
        macro_rules! write(
            ($value:expr) => ({
                let mut tape = Cursor::new(vec![]);
                ok!(tape.give(&Number::Integer($value)));
                tape.into_inner()
            })
        );

        assert_eq!(write!(0), [0x8b]);
        assert_eq!(write!(100), [0xef]);
        assert_eq!(write!(-100), [0x27]);
        assert_eq!(write!(1000), [0xfa, 0x7c]);
        assert_eq!(write!(-1000), [0xfe, 0x7c]);
        assert_eq!(write!(10000), [0x1c, 0x27, 0x10]);
        assert_eq!(write!(-10000), [0x1c, 0xd8, 0xf0]);
        assert_eq!(write!(100000), [0x1d, 0x00, 0x01, 0x86, 0xa0]);
        assert_eq!(write!(-100000), [0x1d, 0xff, 0xfe, 0x79, 0x60]);

        assert_eq!(write!(107).len(), 1);
        assert_eq!(write!(108).len(), 2);
        assert_eq!(write!(-107).len(), 1);
        assert_eq!(write!(-108).len(), 2);
        assert_eq!(write!(1131).len(), 2);
        assert_eq!(write!(1132).len(), 3);
        assert_eq!(write!(-1131).len(), 2);
        assert_eq!(write!(-1132).len(), 3);
        assert_eq!(write!(32767).len(), 3);
        assert_eq!(write!(32768).len(), 5);
        assert_eq!(write!(-32768).len(), 3);
        assert_eq!(write!(-32769).len(), 5);

        for value in [
            0,
            1,
            -1,
            107,
            108,
            -107,
            -108,
            1131,
            1132,
            -1131,
            -1132,
            32767,
            32768,
            -32768,
            -32769,
            i32::MAX,
            i32::MIN,
        ] {
            let mut tape = Cursor::new(write!(value));
            assert_eq!(ok!(tape.take::<Number>()), Number::Integer(value));
        }
    }

    #[test]
    fn write_real() {
        macro_rules! write(
            ($value:expr) => ({
                let mut tape = Cursor::new(vec![]);
                ok!(tape.give(&Number::Real($value)));
                tape.into_inner()
            })
        );

        assert_eq!(write!(-2.25), [0x1e, 0xe2, 0xa2, 0x5f]);
        // The specification encodes this value as 0.140541e-3, which does not survive a round trip,
        // since the original spelling is not retained; the shortest representation is used instead.
        assert_eq!(write!(0.140541e-3), [0x1e, 0x1a, 0x40, 0x54, 0x1c, 0x4f]);
        assert_eq!(write!(0.0), [0x1e, 0x0f]);
        assert_eq!(write!(1e10), [0x1e, 0x1b, 0x10, 0xff]);

        for value in [
            0.0,
            1.0,
            -1.0,
            0.5,
            2.002,
            0.140541e-3,
            1e10,
            -1e-10,
            1234.5678,
        ] {
            let mut tape = Cursor::new(write!(value));
            assert_eq!(ok!(tape.take::<Number>()), Number::Real(value));
        }

        let mut tape = Cursor::new(vec![]);
        assert!(tape.give(&Number::Real(f32::NAN)).is_err());
        assert!(tape.give(&Number::Real(f32::INFINITY)).is_err());
    }
}
