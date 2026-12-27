use std::str::FromStr;

use common::{AppResult, error::AppError};

use crate::url::{error::UrlError, schema::Schema};

pub(crate) mod error;
pub(crate) mod schema;

const PATH_PATTERNS: &[&str] = &["../", "./", "~/", "/"];

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Url {
    schema: Option<Schema>,
    username: Option<String>,
    password: Option<String>,
    host: Option<String>,
    port: Option<u16>,
    path: Option<String>,
    query: Option<String>,
    fragment: Option<String>,
}

impl Url {
    pub fn parse<U: AsRef<str>>(url: U) -> AppResult<Self> {
        let mut url = url.as_ref();
        if url.is_empty() {
            return Err(UrlError::EmptyUrl.into());
        }
        let schema = Schema::parse(url.as_bytes());
        let schema_len = if let Some(schema) = &schema {
            schema.len()
        } else {
            0
        };
        if url.len() < schema_len {
            return Err(UrlError::InvalidUrl.into());
        }
        url = &url[schema_len..];
        let (mut url, fragment) = parse_fragment(url);
        match &schema {
            Some(Schema::Http | Schema::Https) => {
                if !url.starts_with("//") {
                    return Err(UrlError::InvalidUrl.into());
                }
                url = &url[2..];
            }
            Some(Schema::File) => {
                return Ok(Self {
                    schema: Some(Schema::File),
                    username: None,
                    password: None,
                    host: None,
                    port: None,
                    path: Some(url.to_string()),
                    query: None,
                    fragment,
                });
            }
            None => {}
        }
        let (url, query) = parse_query(url);
        let (url, path) = parse_path(url);
        let (creds, host_port) = parse_creds_host_port(url)?;
        let (host, port) = parse_host_port(host_port)?;
        let (username, password) = parse_creds(creds);
        Ok(Self {
            schema,
            username,
            password,
            host,
            port,
            path,
            query,
            fragment,
        })
    }

    pub fn schema(&self) -> Option<&Schema> {
        self.schema.as_ref()
    }

    pub fn username(&self) -> Option<&String> {
        self.username.as_ref()
    }

    pub fn password(&self) -> Option<&String> {
        self.password.as_ref()
    }

    pub fn host(&self) -> Option<&String> {
        self.host.as_ref()
    }

    pub fn port(&self) -> Option<&u16> {
        self.port.as_ref()
    }

    pub fn path(&self) -> Option<&String> {
        self.path.as_ref()
    }

    pub fn query(&self) -> Option<&String> {
        self.query.as_ref()
    }

    pub fn fragment(&self) -> Option<&String> {
        self.fragment.as_ref()
    }

    pub fn host_port(&self) -> Option<String> {
        let host = self.host()?;
        if let Some(port) = self.port {
            return Some(format!("{}:{}", host, port));
        } else if let Some(Schema::Http) = self.schema() {
            return Some(format!("{}:80", host));
        } else if let Some(Schema::Https) = self.schema() {
            return Some(format!("{}:443", host));
        }
        None
    }

    pub fn is_path_url(&self) -> bool {
        self.schema.is_some_and(|s| s == Schema::File) || self.host.is_none() && self.path.is_some()
    }

    pub fn set_schema(&mut self, schema: Schema) {
        self.schema = Some(schema);
    }

    pub fn set_host(&mut self, host: String) {
        self.host = Some(host);
    }

    pub fn set_port(&mut self, port: u16) {
        self.port = Some(port);
    }

    pub fn base_url(&self) -> Self {
        let mut base_url = Self::default();
        match &self.schema {
            Some(Schema::Http) => base_url.set_schema(Schema::Http),
            Some(Schema::Https) => base_url.set_schema(Schema::Https),
            _ => {}
        }
        if let Some(host) = self.host.clone() {
            base_url.set_host(host);
        }
        if let Some(port) = &self.port {
            base_url.set_port(*port);
        }
        base_url
    }

    pub fn replace(&mut self, other: &Self) {
        if let Some(schema) = other.schema {
            self.schema = Some(schema);
        }
        if let Some(host) = other.host.clone() {
            self.host = Some(host);
        }
        if let Some(port) = other.port {
            self.port = Some(port);
        }
    }
}

impl FromStr for Url {
    type Err = AppError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s)
    }
}

impl TryFrom<String> for Url {
    type Error = AppError;

    fn try_from(url: String) -> Result<Self, AppError> {
        Self::parse(url)
    }
}

pub trait TryIntoUrl {
    fn try_into_url(self) -> AppResult<Url>;
}

impl TryIntoUrl for String {
    fn try_into_url(self) -> AppResult<Url> {
        self.try_into()
    }
}

impl TryIntoUrl for &str {
    fn try_into_url(self) -> AppResult<Url> {
        Url::from_str(self)
    }
}

impl TryIntoUrl for Url {
    fn try_into_url(self) -> AppResult<Url> {
        Ok(self)
    }
}

impl std::fmt::Display for Url {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if let Some(username) = &self.username
            && let Some(password) = &self.password
        {
            write!(f, "{username}:{password}@")?;
        }
        if let Some(schema) = &self.schema {
            write!(f, "{schema}://",)?;
        }
        if let Some(host) = &self.host {
            write!(f, "{host}")?;
        }
        if let Some(port) = &self.port {
            write!(f, ":{}", *port)?;
        }
        if let Some(path) = &self.path {
            write!(f, "{path}")?;
        }
        if let Some(query) = &self.query {
            write!(f, "{query}")?;
        }
        if let Some(fragment) = &self.fragment {
            write!(f, "{fragment}")?;
        }
        Ok(())
    }
}

fn parse_fragment(url: &str) -> (&str, Option<String>) {
    if let Some(index) = url.find('#') {
        let fragment = if index == url.len() {
            None
        } else {
            Some(url[index + 1..].to_string())
        };
        (&url[..index], fragment)
    } else {
        (url, None)
    }
}

fn parse_query(url: &str) -> (&str, Option<String>) {
    if let Some(index) = url.find('?') {
        let query = if index == url.len() {
            None
        } else {
            Some(url[index + 1..].to_string())
        };
        (&url[..index], query)
    } else {
        (url, None)
    }
}

fn parse_path(url: &str) -> (&str, Option<String>) {
    if let Some(index) = find_first(url, PATH_PATTERNS) {
        let path = if index == url.len() {
            None
        } else {
            Some(url[index..].to_string())
        };
        (&url[..index], path)
    } else {
        (url, None)
    }
}

fn parse_creds_host_port(url: &str) -> AppResult<(Option<&str>, &str)> {
    if let Some(index) = url.find('@') {
        if index == url.len() {
            return Err(UrlError::InvalidUrl.into());
        }
        Ok((Some(&url[..index]), &url[index + 1..]))
    } else {
        Ok((None, url))
    }
}

fn parse_host_port(host_port: &str) -> AppResult<(Option<String>, Option<u16>)> {
    if host_port.is_empty() {
        Ok((None, None))
    } else if let Some(index) = host_port.find(':') {
        if index == host_port.len() {
            return Err(UrlError::InvalidUrl.into());
        }
        let host = &host_port[..index];
        let port = &host_port[index + 1..];
        let port: u16 = port.parse()?;
        Ok((Some(host.to_string()), Some(port)))
    } else {
        Ok((Some(host_port.to_string()), None))
    }
}

fn parse_creds(creds: Option<&str>) -> (Option<String>, Option<String>) {
    if let Some(creds) = creds
        && let Some(index) = creds.find(':')
    {
        if index == creds.len() {
            (Some(creds[..index].to_string()), None)
        } else {
            (
                Some(creds[..index].to_string()),
                Some(creds[index + 1..].to_string()),
            )
        }
    } else {
        (None, None)
    }
}

fn find_first(s: &str, patterns: &[&str]) -> Option<usize> {
    patterns.iter().filter_map(|p| s.find(p)).min_by_key(|i| *i)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_complex_url() {
        let url =
            Url::parse("https://user:password@example.com:8080/path?query=find#root").unwrap();
        assert_eq!(url.schema.unwrap(), Schema::Https);
        assert_eq!(url.username.unwrap(), "user");
        assert_eq!(url.password.unwrap(), "password");
        assert_eq!(url.host.unwrap(), "example.com");
        assert_eq!(url.port.unwrap(), 8080);
        assert_eq!(url.path.unwrap(), "/path");
        assert_eq!(url.query.unwrap(), "query=find");
        assert_eq!(url.fragment.unwrap(), "root");
    }

    #[test]
    fn parse_file() {
        let url = Url::parse("file:/home/root/password").unwrap();
        assert_eq!(url.schema.unwrap(), Schema::File);
        assert_eq!(url.path.unwrap(), "/home/root/password");
        assert!(url.username.is_none());
        assert!(url.password.is_none());
        assert!(url.host.is_none());
        assert!(url.port.is_none());
        assert!(url.query.is_none());
        assert!(url.fragment.is_none());
    }

    #[test]
    fn parse_url_with_path_only() {
        let url = Url::parse("./home/root/password").unwrap();
        assert!(url.host.is_none());
        assert!(url.is_path_url());
        assert_eq!(url.path.unwrap(), "./home/root/password");
    }

    #[test]
    fn parse_url_get_base_url() {
        let url = Url::parse("https://example.com:1337/some/path?query=some").unwrap();
        let base_url = url.base_url();
        assert_eq!(base_url.schema.unwrap(), Schema::Https);
        assert_eq!(base_url.host.unwrap(), "example.com");
        assert_eq!(base_url.port.unwrap(), 1337);
    }
}
