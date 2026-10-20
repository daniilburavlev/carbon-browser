use std::num::ParseIntError;

use common_macros::Constructors;
use thiserror::Error;

#[derive(Clone, Debug, Error, Constructors)]
pub enum AppError {
    #[error("invalid argument: {0}")]
    InvalidArgument(String),
    #[error("invalid state: {0}")]
    InvalidState(String),
    #[error("I/O: {0}")]
    IO(String),
}

impl AppError {
    pub fn expected_symbol_at(b: u8, position: usize) -> Self {
        Self::InvalidArgument(format!("expected {b} at {position}"))
    }
}

impl From<ParseIntError> for AppError {
    fn from(e: ParseIntError) -> Self {
        Self::InvalidArgument(e.to_string())
    }
}

impl From<std::io::Error> for AppError {
    fn from(e: std::io::Error) -> Self {
        Self::IO(e.to_string())
    }
}
