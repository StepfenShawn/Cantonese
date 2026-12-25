use std::collections::HashMap;

use crate::lexer::LexError;
use crate::parser::ParseError;

#[derive(Debug, thiserror::Error)]
pub enum CodegenError {
    #[error("unsupported AST node: {0}")]
    Unsupported(String),
    #[error("parse error: {0}")]
    Parse(#[from] ParseError),
    #[error("lex error: {0}")]
    Lex(#[from] LexError),
    #[error("type checker error")]
    TypeError(String),
    #[error("llvm error: {0}")]
    Llvm(String),
}

pub type LineMap = HashMap<usize, Vec<usize>>;

#[cfg(feature = "llvm")]
pub mod llvm;
pub mod modules;
pub mod py;
