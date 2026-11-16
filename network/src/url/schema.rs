use crate::util::eq_ignore_case;

pub const HTTP_SCHEMA: &str = "http";
pub const HTTPS_SCHEMA: &str = "https";
pub const FILE_SCHEMA: &str = "file";

const MIN_SCHEMA_LEN: usize = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Schema {
    Http,
    Https,
    File,
}

impl Schema {
    pub fn parse(url: &[u8]) -> Option<Self> {
        if url.len() < MIN_SCHEMA_LEN {
            return None;
        }
        if eq_ignore_case(url, 0, 'h')
            && eq_ignore_case(url, 1, 't')
            && eq_ignore_case(url, 2, 't')
            && eq_ignore_case(url, 3, 'p')
            && eq_ignore_case(url, 4, ':')
        {
            Some(Self::Http)
        } else if eq_ignore_case(url, 0, 'h')
            && eq_ignore_case(url, 1, 't')
            && eq_ignore_case(url, 2, 't')
            && eq_ignore_case(url, 3, 'p')
            && eq_ignore_case(url, 4, 's')
            && eq_ignore_case(url, 5, ':')
        {
            Some(Self::Https)
        } else if eq_ignore_case(url, 0, 'f')
            && eq_ignore_case(url, 1, 'i')
            && eq_ignore_case(url, 2, 'l')
            && eq_ignore_case(url, 3, 'e')
            && eq_ignore_case(url, 4, ':')
        {
            Some(Self::File)
        } else {
            None
        }
    }

    pub fn len(&self) -> usize {
        match self {
            Self::Http => 5,
            Self::Https => 6,
            Self::File => 5,
        }
    }
}

impl PartialEq<&str> for Schema {
    fn eq(&self, other: &&str) -> bool {
        match self {
            Self::Http => HTTP_SCHEMA == *other,
            Self::Https => HTTPS_SCHEMA == *other,
            Self::File => FILE_SCHEMA == *other,
        }
    }
}

impl std::fmt::Display for Schema {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Http => write!(f, "http"),
            Self::Https => write!(f, "https"),
            Self::File => write!(f, "file"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_schema_parse() {
        assert_eq!(Schema::Http, Schema::parse(b"http:").unwrap());
        assert_eq!(Schema::Https, Schema::parse(b"https:").unwrap());
        assert_eq!(Schema::File, Schema::parse(b"file:").unwrap());
    }

    #[test]
    fn test_case_sensitive() {
        assert_eq!(Schema::Http, Schema::parse(b"HtTp:").unwrap());
        assert_eq!(Schema::Https, Schema::parse(b"HttPs:").unwrap());
        assert_eq!(Schema::File, Schema::parse(b"filE:").unwrap());
    }
}
