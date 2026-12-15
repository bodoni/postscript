//! The following of character strings through their subroutines.

#[cfg(test)]
mod tests;

use crate::Result;
use crate::compact1::font_set::{Record, Table, character_id_keyed};
use crate::type2::{self, Program, Trace};

// Routines to follow, with the local subroutines of each font dictionary.
pub struct Routines<'l> {
    pub character_strings: &'l [Vec<u8>],
    pub global: &'l [Vec<u8>],
    pub locals: Vec<&'l [Vec<u8>]>,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Routine {
    CharacterString(usize),
    Global(usize),
    Local(usize, usize),
}

// An observer of what is found when following a character string.
pub trait Visitor {
    // Take note of a subroutine call given the calling routine, the start and the end of the
    // operand there, if it comes right before the call, and the routine called, and tell if
    // the call can be handled.
    fn call(
        &mut self,
        caller: Routine,
        operand: Option<(usize, usize)>,
        callee: Routine,
    ) -> Result<bool>;

    // Take note of an operand given its code.
    fn operand(&mut self, _: &[u8]) {}

    // Take note of an operator other than a subroutine call or a return given the number of
    // operands at hand and its code, including any data following it.
    fn operator(&mut self, _: type2::Operator, _: usize, _: &[u8]) -> Result<()> {
        Ok(())
    }
}

// A go-between telling a visitor what a program executes.
struct Tracer<'l, T> {
    visitor: &'l mut T,
    dictionary_id: usize,
    // The routines being executed, the last one being the one at hand.
    routines: Vec<Routine>,
    // The start and the end of the last operand, if nothing has come after it.
    operand: Option<(usize, usize)>,
    supported: bool,
}

impl<'l> Routines<'l> {
    // Return the routines of the first font of a font set with the font dictionary of each
    // glyph.
    pub fn new(table: &'l Table) -> Result<(Self, Vec<usize>)> {
        let count = table.character_strings[0].data.len();
        let (dictionary_ids, locals) = match &table.records[0] {
            Record::CharacterIDKeyed(record) => (
                dictionary_ids(&record.encoding, count),
                record
                    .dictionaries
                    .iter()
                    .map(|dictionary| &dictionary.subroutines.0.data[..])
                    .collect::<Vec<_>>(),
            ),
            Record::CharacterNameKeyed(record) => {
                (vec![0; count], vec![&record.subroutines.0.data[..]])
            }
        };
        if dictionary_ids
            .iter()
            .any(|dictionary_id| *dictionary_id as usize >= locals.len())
        {
            raise!("found a reference to a font dictionary that does not exist");
        }
        let routines = Self {
            character_strings: &table.character_strings[0].0.data,
            global: &table.subroutines.0.data,
            locals,
        };
        Ok((
            routines,
            dictionary_ids.into_iter().map(usize::from).collect(),
        ))
    }

    // Follow a character string as executed given the font dictionary of its glyph, and
    // return whether it could be followed to its end.
    pub fn follow<T: Visitor>(
        &self,
        glyph_id: usize,
        dictionary_id: usize,
        visitor: &mut T,
    ) -> Result<bool> {
        let tracer = Tracer {
            visitor,
            dictionary_id,
            routines: vec![Routine::CharacterString(glyph_id)],
            operand: None,
            supported: true,
        };
        let mut program = Program::with_trace(
            &self.character_strings[glyph_id],
            self.global,
            self.locals[dictionary_id],
            tracer,
        );
        while program.next()?.is_some() {}
        Ok(program.trace().supported)
    }
}

impl<T: Visitor> Trace for Tracer<'_, T> {
    fn call(&mut self, local: bool, index: usize, _: usize) -> Result<bool> {
        let caller = match self.routines.last() {
            Some(routine) => *routine,
            _ => raise!("found a subroutine call without a caller"),
        };
        let callee = if local {
            Routine::Local(self.dictionary_id, index)
        } else {
            Routine::Global(index)
        };
        self.supported = self.visitor.call(caller, self.operand.take(), callee)?;
        self.routines.push(callee);
        Ok(self.supported)
    }

    fn leave(&mut self) {
        self.routines.pop();
        self.operand = None;
    }

    fn operand(&mut self, code: &[u8], start: usize, end: usize) {
        self.operand = Some((start, end));
        self.visitor.operand(&code[start..end]);
    }

    fn operator(
        &mut self,
        operator: type2::Operator,
        operands: usize,
        code: &[u8],
        start: usize,
        end: usize,
    ) -> Result<bool> {
        use type2::Operator::*;

        self.operand = None;
        // The program cannot execute these.
        if let Random | Put | Get = operator {
            self.supported = false;
            return Ok(false);
        }
        self.visitor
            .operator(operator, operands, &code[start..end])?;
        Ok(true)
    }
}

// Return the font dictionaries of the glyphs.
pub fn dictionary_ids(value: &character_id_keyed::encoding::Record, count: usize) -> Vec<u8> {
    match value {
        character_id_keyed::encoding::Record::Format0(value) => value.dictionary_ids.clone(),
        character_id_keyed::encoding::Record::Format3(value) => {
            let mut values = vec![0; count];
            for (index, range) in value.ranges.iter().enumerate() {
                let end = value
                    .ranges
                    .get(index + 1)
                    .map(|range| range.first_glyph_id)
                    .unwrap_or(value.glyph_count) as usize;
                for value in values
                    .iter_mut()
                    .take(end.min(count))
                    .skip(range.first_glyph_id as usize)
                {
                    *value = range.dictionary_id;
                }
            }
            values
        }
    }
}
