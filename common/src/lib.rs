use crate::error::AppError;

pub mod error;
pub mod point;

pub type AppResult<T> = Result<T, AppError>;
