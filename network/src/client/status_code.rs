use common::{AppResult, error::AppError};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StatusCode {
    Ok,
    Created,
    Accepted,
    MovedPermanently,
}

impl StatusCode {
    pub const OK_CODE: u16 = 200;
    pub const CREATED_CODE: u16 = 201;
    pub const ACCEPTED_CODE: u16 = 202;
    pub const MOVED_PERMANENTLY: u16 = 301;

    pub fn parse(code: &str) -> AppResult<Self> {
        let code: u16 = code.parse()?;
        match code {
            Self::OK_CODE => Ok(Self::Ok),
            Self::CREATED_CODE => Ok(Self::Created),
            Self::ACCEPTED_CODE => Ok(Self::Accepted),
            Self::MOVED_PERMANENTLY => Ok(Self::MovedPermanently),
            c => Err(AppError::InvalidArgument(format!(
                "unsupported code: {}",
                c
            ))),
        }
    }

    pub fn is_redirect(&self) -> bool {
        matches!(self, Self::MovedPermanently)
    }
}
