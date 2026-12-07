use crate::Result;

/// An operand of a character-string operator.
pub type Operand = f32;

/// A character-string operation.
pub type Operation = (Operator, Vec<Operand>);

/// A collection of character-string operations.
pub type Operations = Vec<Operation>;

macro_rules! operator {
    (pub $name:ident { $($code:pat => $variant:ident,)+ }) => (
        operator! { @define pub $name { $($variant,)+ } }
        operator! { @implement pub $name { $($code => $variant,)+ } }
    );
    (@define pub $name:ident { $($variant:ident,)* }) => (
        /// An operator.
        #[derive(Clone, Copy, Debug, Eq, PartialEq)]
        pub enum $name { $($variant,)* }
    );
    (@implement pub $name:ident { $($code:pat => $variant:ident,)* }) => (impl $name {
        #[doc(hidden)]
        pub fn from_code(code: u16) -> Result<Self> {
            use self::$name::*;
            Ok(match code {
                $($code => $variant,)+
                code => raise!("found an unknown operator ({code})"),
            })
        }
    });
}

operator! {
    pub Operator {
        // 0x00 => Reserved,
        0x01 => HStem, // hstem
        // 0x02 => Reserved,
        0x03 => VStem, // vstem
        0x04 => VMoveTo, // vmoveto
        0x05 => RLineTo, // rlineto
        0x06 => HLineTo, // hlineto
        0x07 => VLineTo, // vlineto
        0x08 => RRCurveTo, // rrcurveto
        // 0x09 => Reserved,
        0x0a => CallSubr, // callsubr
        0x0b => Return, // return
        // 0x0c => Escape, // escape
        // 0x0d => Reserved,
        0x0e => EndChar, // endchar
        // 0x0f => Reserved,
        // 0x10 => Reserved,
        // 0x11 => Reserved,
        0x12 => HStemHM, // hstemhm
        0x13 => HintMask, // hintmask
        0x14 => CntrMask, // cntrmask
        0x15 => RMoveTo, // rmoveto
        0x16 => HMoveTo, // hmoveto
        0x17 => VStemHM, // vstemhm
        0x18 => RCurveLine, // rcurveline
        0x19 => RLineCurve, // rlinecurve
        0x1a => VVCurveTo, // vvcurveto
        0x1b => HHCurveTo, // hhcurveto
        // 0x1c => ShortInt, // shortint
        0x1d => CallGSubr, // callgsubr
        0x1e => VHCurveTo, // vhcurveto
        0x1f => HVCurveTo, // hvcurveto
        // 0x20..=0xf6 => <numbers>,
        // 0xf7..=0xfe => <numbers>,
        // 0xff => <number>,
        // 0x0c00 => Reserved,
        // 0x0c01 => Reserved,
        // 0x0c02 => Reserved,
        0x0c03 => And, // and
        0x0c04 => Or, // or
        0x0c05 => Not, // not
        // 0x0c06 => Reserved,
        // 0x0c07 => Reserved,
        // 0x0c08 => Reserved,
        0x0c09 => Abs, // abs
        0x0c0a => Add, // add
        0x0c0b => Sub, // sub
        0x0c0c => Div, // div
        // 0x0c0d => Reserved,
        0x0c0e => Neg, // neg
        0x0c0f => Eq, // eq
        // 0x0c10 => Reserved,
        // 0x0c11 => Reserved,
        0x0c12 => Drop, // drop
        // 0x0c13 => Reserved,
        0x0c14 => Put, // put
        0x0c15 => Get, // get
        0x0c16 => IfElse, // ifelse
        0x0c17 => Random, // random
        0x0c18 => Mul, // mul
        // 0x0c19 => Reserved,
        0x0c1a => Sqrt, // sqrt
        0x0c1b => Dup, // dup
        0x0c1c => Exch, // exch
        0x0c1d => Index, // index
        0x0c1e => Roll, // roll
        // 0x0c1f => Reserved,
        // 0x0c20 => Reserved,
        // 0x0c21 => Reserved,
        0x0c22 => HFlex, // hflex
        0x0c23 => Flex, // flex
        0x0c24 => HFlex1, // hflex1
        0x0c25 => Flex1, // flex1
        // 0x0c26..=0x0cff => Reserved,
    }
}
