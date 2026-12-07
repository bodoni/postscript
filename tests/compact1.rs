#[macro_use]
mod support;

macro_rules! operations(
    ($($operator:ident: [$($operand:expr),*],)*) => ({
        use postscript::compact1::{Operations, Operator};
        vec![$((Operator::$operator, vec![$($operand.into()),*]),)*].into_iter().collect::<Operations>()
    });
);

mod compact1 {
    mod character_set;
    mod encoding;
    mod font_set;
    mod header;
    mod index;
    mod operation;
}
