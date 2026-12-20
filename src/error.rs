use std::fmt::Display;

use crate::types::{BinOp, Span};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("parsing error: {0}")]
    Parse(#[from] ParseError),

    #[error("evaluation error: {0}")]
    Eval(#[from] EvalError),

    #[error("deserialization error: {0}")]
    De(#[from] DeserializeError),
}

#[derive(Debug, thiserror::Error)]
pub enum ParseError {
    #[error("invalid syntax")]
    InvalidSyntax,

    #[error("not enough input")]
    Incomplete,

    #[error("trailing garbage")]
    TrailingGarbage,
}

#[derive(Debug, thiserror::Error)]
pub enum EvalError {
    #[error("program has no export expression")]
    NoExport,

    #[error("program has {0} export statements, expected exactly 1")]
    ManyExports(usize),

    #[error("cycle in dependency graph; offending ident: {0}")]
    Cycle(String),

    #[error("undefined reference: {0}")]
    NoReference(String),

    #[error("invalid operands for {op}: {left} and {right}")]
    BadOperands {
        op: BinOp,
        left: String,
        right: String,
    },
}

#[derive(Debug, thiserror::Error)]
pub enum DeserializeError {
    #[error("expected string for enum variant, got {0}")]
    ExpectedEnum(&'static str),

    #[error("unknown enum variant: {0}")]
    UnknownVariant(String),

    #[error("{0}")]
    Custom(String),
}

impl<'a> From<nom::Err<nom::error::Error<Span<'a>>>> for Error {
    fn from(err: nom::Err<nom::error::Error<Span<'a>>>) -> Self {
        match err {
            nom::Err::Error(_) | nom::Err::Failure(_) => Error::Parse(ParseError::InvalidSyntax),
            nom::Err::Incomplete(_) => Error::Parse(ParseError::Incomplete),
        }
    }
}

impl serde::de::Error for Error {
    fn custom<T>(msg: T) -> Self
    where
        T: Display,
    {
        Self::De(DeserializeError::Custom(msg.to_string()))
    }
}
