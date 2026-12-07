use bytewise::q32;

use crate::Result;

pub fn read<T: crate::tape::Read>(tape: &mut T) -> Result<f32> {
    let first = tape.take::<u8>()?;
    Ok(match first {
        0x20..=0xf6 => (first as i32 - 139) as f32,
        0xf7..=0xfa => ((first as i32 - 247) * 256 + tape.take::<u8>()? as i32 + 108) as f32,
        0xfb..=0xfe => (-(first as i32 - 251) * 256 - tape.take::<u8>()? as i32 - 108) as f32,
        0x1c => tape.take::<u16>()? as i16 as i32 as f32,
        0xff => tape.take::<q32>()?.into(),
        _ => raise!("found a malformed number"),
    })
}

pub fn write<T: crate::tape::Write>(tape: &mut T, value: i32) -> Result<()> {
    match value {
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
        _ => raise!("found too large an integer ({value})"),
    }
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    #[test]
    fn integers() {
        for (value, bytes) in [
            (0, vec![0x8b]),
            (-107, vec![0x20]),
            (107, vec![0xf6]),
            (108, vec![0xf7, 0x00]),
            (1131, vec![0xfa, 0xff]),
            (-108, vec![0xfb, 0x00]),
            (-1131, vec![0xfe, 0xff]),
            (1132, vec![0x1c, 0x04, 0x6c]),
            (-32768, vec![0x1c, 0x80, 0x00]),
        ] {
            let mut data = vec![];
            super::write(&mut data, value).unwrap();
            assert_eq!(data, bytes);
            assert_eq!(super::read(&mut Cursor::new(data)).unwrap(), value as f32);
        }
        assert!(super::write(&mut vec![], 32768).is_err());
    }

    #[test]
    fn real() {
        let mut tape = Cursor::new(vec![0xff, 0x00, 0x01, 0x04, 0x5a]);
        assert!(format!("{:.3}", super::read(&mut tape).unwrap()) == "1.017");
    }
}
