//! The putting of the code of subroutines into character strings.

#[cfg(test)]
mod tests;

use crate::Result;
use crate::compact1::font_set::routine::{Flow, Operand, Routine, Routines, Visitor};
use crate::type2;

// The longest character string allowed by the specification.
const MAXIMUM_SIZE: usize = 65535;

// The code of a character string with that of the subroutines in place of the calls.
#[derive(Default)]
struct Expansion(Vec<u8>);

// Return the code of a character string with the code of the subroutines in place of the
// calls, if it can be handled and does not come out too long. The code is copied as it is up to
// where the character string ends, leaving out the calls with their operands and the returns.
pub fn expand(
    routines: &Routines,
    glyph_id: usize,
    dictionary_id: usize,
) -> Result<Option<Vec<u8>>> {
    let mut expansion = Expansion::default();
    Ok(
        match routines.follow(glyph_id, dictionary_id, &mut expansion)? {
            Flow::Unsupported => None,
            _ if expansion.0.len() > MAXIMUM_SIZE => None,
            _ => Some(expansion.0),
        },
    )
}

impl Visitor for Expansion {
    // The operand is removed from where it has been copied to, which is what the token tells.
    // It might have been pushed by another routine than the calling one.
    fn call(&mut self, _: Routine, operand: &Operand, _: Routine) -> Result<bool> {
        self.0
            .drain(operand.token..operand.token + (operand.end - operand.start));
        Ok(true)
    }

    fn operand(&mut self, code: &[u8]) -> usize {
        let token = self.0.len();
        self.0.extend_from_slice(code);
        token
    }

    fn operator(&mut self, _: type2::Operator, _: usize, code: &[u8]) -> Result<()> {
        self.0.extend_from_slice(code);
        Ok(())
    }
}
