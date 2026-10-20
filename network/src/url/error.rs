use common::error::AppError;
use thiserror::Error;

#[derive(Clone, Debug, Error)]
pub(crate) enum UrlError {
    #[error("empty URL")]
    EmptyUrl,
    #[error("invalid URL")]
    InvalidUrl,
}

impl From<UrlError> for AppError {
    fn from(value: UrlError) -> Self {
        Self::InvalidArgument(value.to_string())
    }
}
