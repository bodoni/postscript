//! The putting of the code of subroutines into character strings.

#[cfg(test)]
mod tests;

use crate::Result;
use crate::compact1::font_set::routine::{Routine, Routines, Visitor};
use crate::compact1::font_set::{Record, Table};
use crate::compact1::index::Index;
use crate::compact1::{Operations, Operator};
use crate::type2;

// The longest character string allowed by the specification.
const MAXIMUM_SIZE: usize = 65535;

// The operator removing an operand.
const DROP: [u8; 2] = [0x0c, 0x12];

// The code of a character string with that of the subroutines in place of the calls, and where
// each of the operands at its end starts.
#[derive(Default)]
struct Expansion {
    code: Vec<u8>,
    operands: Vec<usize>,
}

impl Table {
    /// Put the code of the subroutines into the character strings calling them, remove the
    /// subroutines, and return whether it has been done.
    ///
    /// Nothing is changed if a character string uses storage operators or random numbers or
    /// comes out longer than 65535 bytes. Font sets with more than one font are not supported.
    pub fn flatten(&mut self) -> Result<bool> {
        if self.character_strings.len() != 1 || self.records.len() != 1 {
            raise!("found a font set with a number of fonts other than one");
        }
        let (routines, dictionary_ids) = Routines::new(self)?;
        // All character strings are followed, even after an unsupported one, so that each is
        // checked.
        let mut data = Vec::with_capacity(dictionary_ids.len());
        let mut supported = true;
        for (glyph_id, dictionary_id) in dictionary_ids.into_iter().enumerate() {
            match expand(&routines, glyph_id, dictionary_id)? {
                Some(code) => data.push(code),
                _ => supported = false,
            }
        }
        if !supported {
            return Ok(false);
        }

        let index = &mut self.character_strings[0].0;
        index.data = data;
        index.offsets = vec![];
        let clear = |index: &mut Index| {
            index.object_count = 0;
            index.offsets = vec![];
            index.data = vec![];
        };
        clear(&mut self.subroutines.0);
        let clear_local = |operations: &mut Operations, index: &mut Index| {
            clear(index);
            operations.remove(Operator::Subroutines);
        };
        match &mut self.records[0] {
            Record::CharacterIDKeyed(record) => {
                for dictionary in record.dictionaries.iter_mut() {
                    clear_local(&mut dictionary.operations, &mut dictionary.subroutines.0);
                }
            }
            Record::CharacterNameKeyed(record) => {
                clear_local(&mut record.operations, &mut record.subroutines.0);
            }
        }
        Ok(true)
    }
}

// Return the code of a character string with the code of the subroutines in place of the
// calls, if it can be handled and does not come out too long. The code is copied as it is up to
// where the character string ends, leaving out the calls with their operands and the returns.
fn expand(routines: &Routines, glyph_id: usize, dictionary_id: usize) -> Result<Option<Vec<u8>>> {
    let mut expansion = Expansion::default();
    if !routines.follow(glyph_id, dictionary_id, &mut expansion)?
        || expansion.code.len() > MAXIMUM_SIZE
    {
        return Ok(None);
    }
    Ok(Some(expansion.code))
}

impl Visitor for Expansion {
    // The operand telling the subroutine is the last one, whichever routine it comes from. It
    // is removed if it is given as it is, and it is dropped when executed if it is computed.
    fn call(&mut self, _: Routine, _: Option<(usize, usize)>, _: Routine) -> Result<bool> {
        match self.operands.pop() {
            Some(start) => self.code.truncate(start),
            _ => {
                self.operands.clear();
                self.code.extend_from_slice(&DROP);
            }
        }
        Ok(true)
    }

    fn operand(&mut self, code: &[u8]) {
        self.operands.push(self.code.len());
        self.code.extend_from_slice(code);
    }

    fn operator(&mut self, _: type2::Operator, _: usize, code: &[u8]) -> Result<()> {
        self.operands.clear();
        self.code.extend_from_slice(code);
        Ok(())
    }
}
