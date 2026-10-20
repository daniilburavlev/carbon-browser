use crate::error::AppError;

pub mod error;

pub type AppResult<T> = Result<T, AppError>;
