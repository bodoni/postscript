//! The following of character strings through their subroutines.

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::io::Cursor;

use crate::Result;
use crate::tape::Read;
use crate::type2;

// The deepest nesting of subroutine calls allowed by the specification.
const MAXIMUM_DEPTH: usize = 10;

// Routines to follow, with the subroutine calls found in each keyed by the start of the operand.
pub struct Routines<'l> {
    pub character_strings: &'l [Vec<u8>],
    pub global: &'l [Vec<u8>],
    pub locals: Vec<&'l [Vec<u8>]>,
    pub calls: BTreeMap<Routine, BTreeMap<usize, (usize, Routine)>>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Flow {
    EndCharacter,
    Return,
    Unsupported,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Routine {
    CharacterString(usize),
    Global(usize),
    Local(usize, usize),
}

#[derive(Default)]
pub struct State {
    // For each integer operand, the routine pushing it, its start and end there, and its value.
    stack: Vec<Option<(Routine, usize, usize, i32)>>,
    stems: usize,
}

impl Routines<'_> {
    // Follow a routine as executed, recording the subroutine calls.
    pub fn follow(
        &mut self,
        routine: Routine,
        dictionary_id: usize,
        state: &mut State,
        depth: usize,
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
                state.stack.push((value.fract() == 0.0).then_some((
                    routine,
                    start,
                    end,
                    value as i32,
                )));
                continue;
            }
            let operator = if first == 0x0c {
                type2::Operator::from_code(tape.take::<u16>()?)?
            } else {
                type2::Operator::from_code(tape.take::<u8>()? as u16)?
            };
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
                    let Some(Some((other, start, end, value))) = state.stack.pop() else {
                        return Ok(Flow::Unsupported);
                    };
                    if other != routine {
                        return Ok(Flow::Unsupported);
                    }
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
                    // A routine reached from glyphs with different local subroutines can call
                    // different ones with the same operand.
                    let calls = self.calls.entry(routine).or_default();
                    if *calls.entry(start).or_insert((end, callee)) != (end, callee) {
                        return Ok(Flow::Unsupported);
                    }
                    if depth >= MAXIMUM_DEPTH {
                        raise!("found too deeply nested subroutines");
                    }
                    match self.follow(callee, dictionary_id, state, depth + 1)? {
                        Flow::Return => {}
                        flow => return Ok(flow),
                    }
                }
                Return => return Ok(Flow::Return),
                EndCharacter => {
                    // The seac form: an optional width, two offsets, and the codes of two
                    // glyphs in the standard encoding.
                    if let 4 | 5 = state.stack.len() {
                        raise!("found an accented character composed with endchar (seac)");
                    }
                    return Ok(Flow::EndCharacter);
                }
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
        }
    }
}
