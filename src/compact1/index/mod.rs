//! Indices.

use crate::Result;
use crate::compact1::{Offset, OffsetSize};

table! {
    @define
    /// An index of variable-sized objects.
    pub struct Index {
        object_count: u16,       // count
        offset_size: OffsetSize, // offSize
        offsets: Vec<Offset>,    // offset
        data: Vec<Vec<u8>>,      // data
    }
}

dereference! { Index::data => [Vec<u8>] }

impl crate::value::Read for Index {
    fn read<T: crate::tape::Read>(tape: &mut T) -> Result<Self> {
        let count = tape.take::<u16>()?;
        if count == 0 {
            return Ok(Index {
                object_count: 0,
                offset_size: 0,
                offsets: vec![],
                data: vec![],
            });
        }
        let offset_size = tape.take::<OffsetSize>()?;
        let mut offsets = Vec::with_capacity(count as usize + 1);
        for _ in 0..(count as usize + 1) {
            let offset = tape.take_given::<Offset, _>(offset_size)?;
            offsets.push(offset);
        }
        if offsets[0] != Offset(1) {
            raise!("found a malformed index");
        }
        let mut data = Vec::with_capacity(count as usize);
        for i in 0..(count as usize) {
            if offsets[i] > offsets[i + 1] {
                raise!("found a malformed index");
            }
            let size = (offsets[i + 1].0 - offsets[i].0) as usize;
            data.push(tape.take_given(size)?);
        }
        Ok(Index {
            object_count: count,
            offset_size,
            offsets,
            data,
        })
    }
}

impl crate::value::Write for Index {
    fn write<T: crate::tape::Write>(&self, tape: &mut T) -> Result<()> {
        let count = match u16::try_from(self.data.len()) {
            Ok(count) => count,
            _ => raise!("found too many entries in an index"),
        };
        tape.give(&count)?;
        if count == 0 {
            return Ok(());
        }
        let mut offsets = Vec::with_capacity(count as usize + 1);
        let mut offset: usize = 1;
        offsets.push(offset);
        for data in self.data.iter() {
            offset = match offset.checked_add(data.len()) {
                Some(offset) => offset,
                _ => raise!("found too large an index"),
            };
            offsets.push(offset);
        }
        // The stored offset size is retained if it suffices, for the sake of reproducibility, and
        // the smallest sufficient one is used otherwise.
        let offset_size = match offset {
            0..=0xff => 1,
            0x100..=0xffff => 2,
            0x10000..=0xffffff => 3,
            0x1000000..=0xffffffff => 4,
            _ => raise!("found too large an index"),
        };
        let offset_size = if (offset_size..=4).contains(&self.offset_size) {
            self.offset_size
        } else {
            offset_size
        };
        tape.give(&offset_size)?;
        for offset in offsets {
            crate::walue::Write::write(&Offset(offset as u32), tape, offset_size)?;
        }
        for data in self.data.iter() {
            tape.give_bytes(data)?;
        }
        Ok(())
    }
}

macro_rules! index {
    ($(#[$attribute:meta])* pub $structure:ident) => (
        index! { @define $(#[$attribute])* pub $structure }
        index! { @read $structure }
    );
    (@define $(#[$attribute:meta])* pub $structure:ident) => (
        $(#[$attribute])*
        #[derive(Clone, Debug)]
        pub struct $structure(pub $crate::compact1::index::Index);
        dereference! { $structure::0 => $crate::compact1::index::Index }

        impl $crate::value::Write for $structure {
            #[inline]
            fn write<T: $crate::tape::Write>(&self, tape: &mut T) -> $crate::Result<()> {
                tape.give(&self.0)
            }
        }
    );
    (@read $structure:ident) => (
        impl $crate::value::Read for $structure {
            #[inline]
            fn read<T: $crate::tape::Read>(tape: &mut T) -> $crate::Result<Self> {
                Ok($structure(tape.take()?))
            }
        }
    );
}

mod character_strings;
mod dictionaries;
mod names;
mod strings;
mod subroutines;

pub use character_strings::CharacterStrings;
pub use dictionaries::Dictionaries;
pub use names::Names;
pub use strings::Strings;
pub use subroutines::Subroutines;

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::Index;
    use crate::tape::{Read, Write};

    macro_rules! ok(($result:expr) => ($result.unwrap()));

    #[test]
    fn write() {
        let mut tape = Cursor::new(vec![]);
        ok!(tape.give(&build(vec![])));
        assert_eq!(tape.into_inner(), [0, 0]);

        let mut tape = Cursor::new(vec![]);
        ok!(tape.give(&build(vec![vec![1, 2], vec![], vec![3]])));
        assert_eq!(tape.into_inner(), [0, 3, 1, 1, 3, 3, 4, 1, 2, 3]);

        let mut index = build(vec![vec![1, 2], vec![], vec![3]]);
        index.offset_size = 2;
        let mut tape = Cursor::new(vec![]);
        ok!(tape.give(&index));
        assert_eq!(
            tape.into_inner(),
            [0, 3, 2, 0, 1, 0, 3, 0, 3, 0, 4, 1, 2, 3],
        );

        for size in [254, 255, 65534, 65535, 16777214, 16777215] {
            let index = build(vec![vec![0; size]]);
            let mut tape = Cursor::new(vec![]);
            ok!(tape.give(&index));
            let offset_size = tape.get_ref()[2];
            let expected = match size + 1 {
                0..=0xff => 1,
                0x100..=0xffff => 2,
                0x10000..=0xffffff => 3,
                _ => 4,
            };
            assert_eq!(offset_size, expected);
            ok!(tape.jump(0));
            assert_eq!(ok!(tape.take::<Index>()).data, index.data);
        }
    }

    fn build(data: Vec<Vec<u8>>) -> Index {
        Index {
            object_count: data.len() as u16,
            offset_size: 0,
            offsets: vec![],
            data,
        }
    }
}
