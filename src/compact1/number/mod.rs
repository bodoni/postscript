#[cfg(test)]
mod tests;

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
