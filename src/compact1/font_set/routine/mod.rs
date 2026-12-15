//! The following of character strings through their subroutines.

#[cfg(test)]
mod tests;

use std::io::Cursor;

use crate::Result;
use crate::compact1::font_set::{Record, Table, character_id_keyed};
use crate::tape::Read;
use crate::type2;

// The deepest nesting of subroutine calls allowed by the specification.
const MAXIMUM_DEPTH: usize = 10;

// Routines to follow, with the local subroutines of each font dictionary.
pub struct Routines<'l> {
    pub character_strings: &'l [Vec<u8>],
    pub global: &'l [Vec<u8>],
    pub locals: Vec<&'l [Vec<u8>]>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Flow {
    EndCharacter,
    Return,
    Unsupported,
}

// An integer operand given by the routine pushing it, its start and end there, and the token
// that the visitor gave for it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Operand {
    pub routine: Routine,
    pub start: usize,
    pub end: usize,
    pub token: usize,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Routine {
    CharacterString(usize),
    Global(usize),
    Local(usize, usize),
}

// An observer of what is found when following a routine.
pub trait Visitor {
    // Take note of a subroutine call given the calling routine, the operand telling the
    // subroutine, and the routine called, and tell if it can be handled.
    fn call(&mut self, caller: Routine, operand: &Operand, callee: Routine) -> Result<bool>;

    // Take note of an operand given its code, and return a token to keep with it.
    fn operand(&mut self, _: &[u8]) -> usize {
        0
    }

    // Take note of an operator other than a subroutine call or a return given the number of
    // operands at hand and its code, including any data following it.
    fn operator(&mut self, _: type2::Operator, _: usize, _: &[u8]) -> Result<()> {
        Ok(())
    }
}

#[derive(Default)]
struct State {
    // The operands with their values, if integers.
    stack: Vec<Option<(Operand, i32)>>,
    stems: usize,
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

    // Follow a character string as executed given the font dictionary of its glyph.
    pub fn follow<T: Visitor>(
        &self,
        glyph_id: usize,
        dictionary_id: usize,
        visitor: &mut T,
    ) -> Result<Flow> {
        self.follow_routine(
            Routine::CharacterString(glyph_id),
            dictionary_id,
            &mut State::default(),
            0,
            visitor,
        )
    }

    fn follow_routine<T: Visitor>(
        &self,
        routine: Routine,
        dictionary_id: usize,
        state: &mut State,
        depth: usize,
        visitor: &mut T,
    ) -> Result<Flow> {
        use type2::Operator::*;

        let code: &[u8] = match routine {
            Routine::CharacterString(index) => &self.character_strings[index],
            Routine::Global(index) => &self.global[index],
            Routine::Local(dictionary_id, index) => &self.locals[dictionary_id][index],
        };
        let mut tape = Cursor::new(code);
        loop {
            let start = tape.position() as usize;
            let Some(first) = code.get(start).copied() else {
                return Ok(Flow::Return);
            };
            if let 0x1c | 0x20..=0xff = first {
                let value = type2::number::read(&mut tape)?;
                let end = tape.position() as usize;
                let operand = Operand {
                    routine,
                    start,
                    end,
                    token: visitor.operand(&code[start..end]),
                };
                state
                    .stack
                    .push((value.fract() == 0.0).then_some((operand, value as i32)));
                continue;
            }
            let operator = if first == 0x0c {
                type2::Operator::from_code(tape.take::<u16>()?)?
            } else {
                type2::Operator::from_code(tape.take::<u8>()? as u16)?
            };
            let operands = state.stack.len();
            match operator {
                HorizontalStem | VerticalStem | HorizontalStemHintMask | VerticalStemHintMask => {
                    state.stems += state.stack.len() >> 1;
                    state.stack.clear();
                }
                HintMask | CounterMask => {
                    state.stems += state.stack.len() >> 1;
                    state.stack.clear();
                    let _: Vec<u8> = tape.take_given((state.stems + 7) >> 3)?;
                }
                CallSubroutine | CallGlobalSubroutine => {
                    let Some(Some((operand, value))) = state.stack.pop() else {
                        return Ok(Flow::Unsupported);
                    };
                    let count = match operator {
                        CallSubroutine => self.locals[dictionary_id].len(),
                        _ => self.global.len(),
                    };
                    let index = value + type2::bias(count);
                    if index < 0 || index as usize >= count {
                        raise!("found no subroutine ({value})");
                    }
                    let callee = match operator {
                        CallSubroutine => Routine::Local(dictionary_id, index as usize),
                        _ => Routine::Global(index as usize),
                    };
                    if !visitor.call(routine, &operand, callee)? {
                        return Ok(Flow::Unsupported);
                    }
                    if depth >= MAXIMUM_DEPTH {
                        raise!("found too deeply nested subroutines");
                    }
                    match self.follow_routine(callee, dictionary_id, state, depth + 1, visitor)? {
                        Flow::Return => {}
                        flow => return Ok(flow),
                    }
                    continue;
                }
                Return => return Ok(Flow::Return),
                EndCharacter => {}
                RelativeMoveTo
                | HorizontalMoveTo
                | VerticalMoveTo
                | RelativeLineTo
                | HorizontalLineTo
                | VerticalLineTo
                | RelativeRelativeCurveTo
                | HorizontalHorizontalCurveTo
                | VerticalVerticalCurveTo
                | HorizontalVerticalCurveTo
                | VerticalHorizontalCurveTo
                | RelativeCurveLine
                | RelativeLineCurve
                | Flex
                | Flex1
                | HorizontalFlex
                | HorizontalFlex1 => state.stack.clear(),
                _ => return Ok(Flow::Unsupported),
            }
            visitor.operator(operator, operands, &code[start..tape.position() as usize])?;
            if let EndCharacter = operator {
                return Ok(Flow::EndCharacter);
            }
        }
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
