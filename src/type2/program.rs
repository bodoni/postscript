use std::io::Cursor;

use crate::Result;
use crate::tape::Read;
use crate::type2::{Operand, Operation, Operator, number};

// The deepest nesting of subroutine calls allowed by the specification.
const MAXIMUM_DEPTH: usize = 10;

/// A character-string program.
pub struct Program<'l, T = ()> {
    routine: Routine<'l>,
    global: &'l [Vec<u8>],
    local: &'l [Vec<u8>],
    stack: Vec<Operand>,
    stems: usize,
    width: Option<Operand>,
    depth: usize,
    trace: T,
}

// An observer of the code of a program as it is executed. The code is told in the order of
// execution by the code of the routine at hand and positions there. The outcomes tell whether
// to go on; the program ends quietly otherwise.
pub trait Trace {
    // Take note of a subroutine call given whether it is local, the index of the subroutine,
    // and the position of the operator.
    fn call(&mut self, _: bool, _: usize, _: usize) -> Result<bool> {
        Ok(true)
    }

    // Take note of a return from a subroutine.
    fn leave(&mut self) {}

    // Take note of an operand given its start and end.
    fn operand(&mut self, _: &[u8], _: usize, _: usize) {}

    // Take note of an operator other than a subroutine call or a return given the number of
    // operands at hand and its start and end, including any data following it.
    fn operator(&mut self, _: Operator, _: usize, _: &[u8], _: usize, _: usize) -> Result<bool> {
        Ok(true)
    }
}

struct Routine<'l> {
    code: &'l [u8],
    tape: Cursor<&'l [u8]>,
    size: usize,
    caller: Option<Box<Routine<'l>>>,
}

impl<'l> Program<'l> {
    /// Create a program.
    #[inline]
    pub fn new(code: &'l [u8], global: &'l [Vec<u8>], local: &'l [Vec<u8>]) -> Self {
        Self::with_trace(code, global, local, ())
    }
}

impl Trace for () {}

impl<'l, T: Trace> Program<'l, T> {
    #[inline]
    pub(crate) fn with_trace(
        code: &'l [u8],
        global: &'l [Vec<u8>],
        local: &'l [Vec<u8>],
        trace: T,
    ) -> Self {
        Program {
            routine: Routine::new(code),
            global,
            local,
            stack: vec![],
            stems: 0,
            width: None,
            depth: 0,
            trace,
        }
    }

    #[inline]
    pub(crate) fn trace(&self) -> &T {
        &self.trace
    }

    /// Return the next operation.
    #[allow(clippy::should_implement_trait)]
    #[allow(unused_comparisons, unused_must_use)]
    pub fn next(&mut self) -> Result<Option<Operation>> {
        use crate::type2::Operator::*;

        macro_rules! pop(
            () => (match self.stack.pop() {
                Some(value) => value,
                _ => raise!("found no operand"),
            });
            (bool) => (match self.stack.pop() {
                Some(value) => value != 0.0,
                _ => raise!("found no operand"),
            });
            (i32) => (match self.stack.pop() {
                Some(value) if value as i32 as Operand == value => value as i32,
                _ => raise!("found an operand of an unexpected type"),
            });
        );
        macro_rules! push(
            ($operand:expr, bool) => ({
                let operand = $operand;
                self.stack.push(if operand { 1.0 } else { 0.0 });
            });
            ($operand:expr) => ({
                let operand = $operand;
                self.stack.push(operand);
            });
        );
        macro_rules! read(($index:expr) => ({
            let length = self.stack.len();
            if $index >= length {
                raise!("found too few operands");
            }
            self.stack[length - 1 - $index]
        }));

        let mut code;
        loop {
            // A subroutine that ends without returning is taken to return.
            while self.routine.done() {
                match self.routine.caller.take() {
                    Some(caller) => {
                        self.routine = *caller;
                        self.depth -= 1;
                        self.trace.leave();
                    }
                    _ => return Ok(None),
                }
            }
            code = self.routine.peek::<u8>()?;
            match code {
                0x1c | 0x20..=0xff => {
                    let start = self.routine.offset();
                    let operand = self.routine.take_operand()?;
                    self.trace
                        .operand(self.routine.code, start, self.routine.offset());
                    push!(operand);
                }
                _ => break,
            }
        }
        let start = self.routine.offset();
        let operator = if code == 0x0c {
            Operator::from_code(self.routine.take::<u16>()?)?
        } else {
            Operator::from_code(self.routine.take::<u8>()? as u16)?
        };
        macro_rules! trace(($operands:expr) => ({
            let end = self.routine.offset();
            if !self.trace.operator(operator, $operands, self.routine.code, start, end)? {
                return Ok(None);
            }
        }));
        match operator {
            HintMask | CounterMask | CallSubroutine | CallGlobalSubroutine | Return => {}
            _ => trace!(self.stack.len()),
        }

        macro_rules! clear(
            (@reduce [$min:expr, $left:expr] []) => ({
                if $min > $left {
                    $min = $left;
                }
            });
            (@reduce [$min:expr, $left:expr] [equal($count:expr), $($tail:tt)*]) => ({
                if $left >= $count {
                    let left = $left - $count;
                    clear!(@reduce [$min, left] [$($tail)*]);
                }
            });
            (@reduce [$min:expr, $left:expr] [maybe_equal($count:expr), $($tail:tt)*]) => ({
                clear!(@reduce [$min, $left] [$($tail)*]);
                if $left >= $count {
                    clear!(@reduce [$min, $left - $count] [$($tail)*]);
                }
            });
            (@reduce [$min:expr, $left:expr] [modulo($count:expr), $($tail:tt)*]) => ({
                for i in 1..($left / $count + 1) {
                    let left = $left - i * $count;
                    clear!(@reduce [$min, left] [$($tail)*]);
                }
            });
            (@reduce [$min:expr, $left:expr] [maybe_modulo($count:expr), $($tail:tt)*]) => ({
                for i in 0..($left / $count + 1) {
                    let left = $left - i * $count;
                    clear!(@reduce [$min, left] [$($tail)*]);
                }
            });
            ($([$($predicate:ident($count:expr)),*]),+) => ({
                let length = self.stack.len();
                let mut min = !0;
                $(clear!(@reduce [min, length] [$($predicate($count),)*]);)+
                if min == !0 {
                    raise!("found malformed operands");
                }
                let mut stack = std::mem::take(&mut self.stack);
                let operands = stack.drain(min..).collect();
                if min > 0 && self.width.is_none() {
                    self.width = Some(stack[min - 1]);
                }
                return Ok(Some((operator, operands)));
            });
        );

        match operator {
            // Path-construction operators
            RelativeMoveTo => clear!([equal(2)]),
            HorizontalMoveTo | VerticalMoveTo => clear!([equal(1)]),
            RelativeLineTo => clear!([modulo(2)]),
            HorizontalLineTo | VerticalLineTo => clear!([equal(1), maybe_modulo(2)], [modulo(2)]),
            RelativeRelativeCurveTo => clear!([modulo(6)]),
            HorizontalHorizontalCurveTo | VerticalVerticalCurveTo => {
                clear!([maybe_equal(1), modulo(4)])
            }
            HorizontalVerticalCurveTo | VerticalHorizontalCurveTo => clear!(
                [equal(4), maybe_modulo(8), maybe_equal(1)],
                [modulo(8), maybe_equal(1)]
            ),
            RelativeCurveLine => clear!([modulo(6), equal(2)]),
            RelativeLineCurve => clear!([modulo(2), equal(6)]),
            Flex => clear!([equal(13)]),
            Flex1 => clear!([equal(11)]),
            HorizontalFlex => clear!([equal(7)]),
            HorizontalFlex1 => clear!([equal(9)]),

            // Terminal operator
            EndCharacter => {
                while let Some(caller) = self.routine.caller.take() {
                    if !self.routine.done() {
                        raise!("found trailing data after the end operator");
                    }
                    std::mem::replace(&mut self.routine, *caller);
                }
                let length = self.stack.len();
                if length > 0 && self.width.is_none() {
                    self.width = Some(self.stack[length - 1]);
                }
                return Ok(None);
            }

            // Hint operators
            HorizontalStem | VerticalStem | HorizontalStemHintMask | VerticalStemHintMask => {
                self.stems += self.stack.len() >> 1;
                clear!([equal(2), maybe_modulo(2)]);
            }
            HintMask | CounterMask => {
                let operands = self.stack.len();
                self.stems += operands >> 1;
                let _: Vec<u8> = self.routine.take_given((self.stems + 7) >> 3)?;
                trace!(operands);
                clear!([equal(0)]);
            }

            // Arithmetic operators
            Absolute => push!(pop!().abs()),
            Add => push!(pop!() + pop!()),
            Subtract => {
                let (right, left) = (pop!(), pop!());
                push!(left - right);
            }
            Divide => {
                let (right, left) = (pop!(), pop!());
                push!(left / right);
            }
            Negate => push!(-pop!()),
            // Random =>
            Multiply => push!(pop!() * pop!()),
            SquareRoot => push!(pop!().sqrt()),
            #[allow(dropping_copy_types)]
            Drop => std::mem::drop(pop!()),
            Exchange => {
                let (right, left) = (pop!(), pop!());
                push!(right);
                push!(left);
            }
            Index => {
                let i = pop!(i32);
                push!(read!(if i >= 0 { i as usize } else { 0 }));
            }
            Roll => {
                let (shift, span) = (pop!(i32), pop!(i32));
                let length = self.stack.len();
                if span < 0 {
                    raise!("found an invalid operand");
                } else if span as usize > length {
                    raise!("found too few operands");
                } else if span > 0 {
                    let position = length - span as usize;
                    match shift.cmp(&0) {
                        std::cmp::Ordering::Greater => {
                            for _ in 0..shift {
                                let operand = pop!();
                                self.stack.insert(position, operand);
                            }
                        }
                        std::cmp::Ordering::Less => {
                            for _ in 0..(-shift) {
                                push!(self.stack.remove(position));
                            }
                        }
                        _ => {}
                    }
                }
            }
            Duplicate => push!(read!(0)),

            // Storage operators
            // Put =>
            // Get =>

            // Conditional operators
            And => {
                let (right, left) = (pop!(bool), pop!(bool));
                push!(left && right, bool);
            }
            Or => {
                let (right, left) = (pop!(bool), pop!(bool));
                push!(left || right, bool);
            }
            Not => push!(!pop!(bool), bool),
            Equal => {
                let (right, left) = (pop!(), pop!());
                push!(left == right, bool);
            }
            IfElse => {
                let (right, left, no, yes) = (pop!(), pop!(), pop!(), pop!());
                push!(if left <= right { yes } else { no });
            }

            // Subroutine operators
            CallSubroutine | CallGlobalSubroutine => {
                let address = pop!(i32);
                let local = operator == CallSubroutine;
                let subroutines = if local { self.local } else { self.global };
                let count = subroutines.len();
                let i = address + bias(count);
                if i < 0 || i as usize >= count {
                    raise!("found no subroutine ({address})");
                }
                if self.depth >= MAXIMUM_DEPTH {
                    raise!("found too deeply nested subroutines");
                }
                if !self.trace.call(local, i as usize, start)? {
                    return Ok(None);
                }
                self.depth += 1;
                let mut routine = Routine::new(&subroutines[i as usize]);
                std::mem::swap(&mut self.routine, &mut routine);
                self.routine.caller = Some(Box::new(routine));
            }
            Return => {
                let caller = match self.routine.caller.take() {
                    Some(caller) => caller,
                    _ => raise!("found a return operator without a caller"),
                };
                std::mem::replace(&mut self.routine, *caller);
                self.depth -= 1;
                self.trace.leave();
            }

            operator => raise!("found an unknown operator ({operator:?})"),
        };
        self.next()
    }

    /// Return the width difference with respect to the nominal width.
    #[inline]
    pub fn width(&self) -> Option<Operand> {
        self.width
    }
}

impl<'l> Routine<'l> {
    #[inline]
    fn new(code: &'l [u8]) -> Routine<'l> {
        Routine {
            code,
            tape: Cursor::new(code),
            size: code.len(),
            caller: None,
        }
    }

    #[inline]
    fn done(&self) -> bool {
        self.offset() == self.size
    }

    #[inline]
    fn offset(&self) -> usize {
        self.tape.position() as usize
    }

    #[inline]
    fn take_operand(&mut self) -> Result<Operand> {
        number::read(&mut self.tape)
    }
}

dereference! { Routine<'l>::tape => Cursor<&'l [u8]> }

#[inline]
pub fn bias(count: usize) -> i32 {
    if count < 1240 {
        107
    } else if count < 33900 {
        1131
    } else {
        32768
    }
}

#[cfg(test)]
mod tests {
    use super::Program;
    use crate::type2::Operator;

    macro_rules! ok(($result:expr) => ($result.unwrap()));

    const CALL: u8 = 0x1d;
    const END: u8 = 0x0e;
    const LINE: u8 = 0x05;
    const MOVE: u8 = 0x15;
    const RETURN: u8 = 0x0b;

    // The operand of the first subroutine out of fewer than 1240.
    const FIRST: u8 = 139 - 107;

    #[test]
    fn nesting() {
        // Each subroutine calls the next one, and the last one returns.
        let chain = |count: usize| -> Vec<Vec<u8>> {
            (0..count)
                .map(|index| {
                    if index + 1 < count {
                        vec![FIRST + index as u8 + 1, CALL, RETURN]
                    } else {
                        vec![RETURN]
                    }
                })
                .collect()
        };
        let run = |global: &[Vec<u8>]| {
            let mut program = Program::new(&[FIRST, CALL, END], global, &[]);
            while program.next()?.is_some() {}
            crate::Result::Ok(())
        };
        ok!(run(&chain(10)));
        assert!(run(&chain(11)).is_err());
        // The subroutine calls itself.
        assert!(run(&[vec![FIRST, CALL]]).is_err());
    }

    #[test]
    fn without_return() {
        // A subroutine running off its end is taken to return.
        let global = [vec![139, 139, MOVE]];
        let mut program = Program::new(&[FIRST, CALL, 140, 141, LINE, END], &global, &[]);
        let mut operations = vec![];
        while let Some(operation) = ok!(program.next()) {
            operations.push(operation);
        }
        assert_eq!(
            operations,
            [
                (Operator::RelativeMoveTo, vec![0.0, 0.0]),
                (Operator::RelativeLineTo, vec![1.0, 2.0]),
            ],
        );
    }
}
