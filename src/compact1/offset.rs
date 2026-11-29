use crate::Result;

/// An offset.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct Offset(pub u32);

/// An offset size.
pub type OffsetSize = u8;

impl crate::walue::Read<'static> for Offset {
    type Parameter = OffsetSize;

    fn read<T: crate::tape::Read>(tape: &mut T, size: OffsetSize) -> Result<Self> {
        Ok(Offset(match size {
            1 => tape.take::<u8>()? as u32,
            2 => tape.take::<u16>()? as u32,
            3 => {
                let value: [u8; 3] = tape.take()?;
                u32::from_be_bytes([0, value[0], value[1], value[2]])
            }
            4 => tape.take::<u32>()?,
            _ => raise!("found a malformed offset"),
        }))
    }
}

impl crate::walue::Write<'static> for Offset {
    type Parameter = OffsetSize;

    fn write<T: crate::tape::Write>(&self, tape: &mut T, size: OffsetSize) -> Result<()> {
        let bytes = self.0.to_be_bytes();
        match size {
            1..=4 => {
                if bytes[..(4 - size as usize)].iter().any(|&byte| byte != 0) {
                    raise!("found too large an offset");
                }
                tape.give_bytes(&bytes[(4 - size as usize)..])
            }
            _ => raise!("found a malformed offset size"),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use crate::compact1::Offset;
    use crate::walue::{Read, Write};

    macro_rules! ok(($result:expr) => ($result.unwrap()));

    #[test]
    fn read() {
        let mut tape = Cursor::new(vec![1, 2, 3, 4, 5, 6, 7, 8, 9, 10]);

        assert_eq!(ok!(Offset::read(&mut tape, 1)).0, 0x01);
        assert_eq!(ok!(Offset::read(&mut tape, 2)).0, 0x0203);
        assert_eq!(ok!(Offset::read(&mut tape, 3)).0, 0x040506);
        assert_eq!(ok!(Offset::read(&mut tape, 4)).0, 0x0708090a);
    }

    #[test]
    fn write() {
        let mut tape = Cursor::new(vec![]);
        ok!(Offset(0x01).write(&mut tape, 1));
        ok!(Offset(0x0203).write(&mut tape, 2));
        ok!(Offset(0x040506).write(&mut tape, 3));
        ok!(Offset(0x0708090a).write(&mut tape, 4));
        assert_eq!(tape.into_inner(), [1, 2, 3, 4, 5, 6, 7, 8, 9, 10]);

        let mut tape = Cursor::new(vec![]);
        assert!(Offset(0x0100).write(&mut tape, 1).is_err());
        assert!(Offset(0x010000).write(&mut tape, 2).is_err());
        assert!(Offset(0x01000000).write(&mut tape, 3).is_err());
        assert!(Offset(0x01).write(&mut tape, 5).is_err());
    }
}
