use std::{
    collections::{BTreeMap, HashMap},
    hash::Hash,
};

use common::AppResult;

use crate::client::keep_alive::KeepAlive;

const ACCEPT: &str = "Accept";
const AUTHORIZATION_HEADER: &str = "Authorization";
const USER_AGENT_HEADER: &str = "User-Agent";
const CONTENT_TYPE_HEADER: &str = "Content-Type";
const CONTENT_LENGTH_HEADER: &str = "Content-Length";
const HOST_HEADER: &str = "Host";
const TRANSFER_ENCODING: &str = "Transfer-Encoding";
const CONNECTION: &str = "Connection";
const KEEP_ALIVE: &str = "Keep-Alive";
const LOCATION: &str = "Location";

const ACCEPT_UPPER: &str = "ACCEPT";
const AUTHORIZATION_HEADER_UPPER: &str = "AUTHORIZATION";
const USER_AGENT_HEADER_UPPER: &str = "USER-AGENT";
const CONTENT_TYPE_HEADER_UPPER: &str = "CONTENT-TYPE";
const CONTENT_LENGTH_HEADER_UPPER: &str = "CONTENT-LENGTH";
const HOST_HEADER_UPPER: &str = "HOST";
const TRANSFER_ENCODING_UPPER: &str = "TRANSFER-ENCODING";
const CONNECTION_UPPER: &str = "CONNECTION";
const KEEP_ALIVE_UPPER: &str = "KEEP-ALIVE";
const LOCATION_UPPER: &str = "LOCATION";

pub const CHUNKED: &str = "chunked";
pub const CLOSE: &str = "close";
pub const KEEP_ALIVE_VALUE: &str = "keep-alive";
pub const USER_AGENT_VALUE: &str = "Ufo(0.0.1)";
pub const ACCEPT_VALUE: &str = "*/*";

#[derive(Clone, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub enum Header {
    Accept,
    KeepAlive,
    Authorization,
    ContentType,
    ContentLength,
    Connection,
    Host,
    UserAgent,
    TransferEncoding,
    Location,
    Unknown(String),
}

impl Header {
    pub fn parse(header: &str) -> Self {
        match header.to_uppercase().as_str() {
            ACCEPT_UPPER => Self::Accept,
            AUTHORIZATION_HEADER_UPPER => Self::Authorization,
            USER_AGENT_HEADER_UPPER => Self::UserAgent,
            CONTENT_TYPE_HEADER_UPPER => Self::ContentType,
            CONTENT_LENGTH_HEADER_UPPER => Self::ContentLength,
            HOST_HEADER_UPPER => Self::Host,
            TRANSFER_ENCODING_UPPER => Self::TransferEncoding,
            CONNECTION_UPPER => Self::Connection,
            KEEP_ALIVE_UPPER => Self::KeepAlive,
            LOCATION_UPPER => Self::Location,
            h => Self::Unknown(h.to_string()),
        }
    }

    pub fn value(&self) -> &str {
        match self {
            Self::Accept => ACCEPT,
            Self::Authorization => AUTHORIZATION_HEADER,
            Self::UserAgent => USER_AGENT_HEADER,
            Self::ContentType => CONTENT_TYPE_HEADER,
            Self::ContentLength => CONTENT_LENGTH_HEADER,
            Self::Host => HOST_HEADER,
            Self::TransferEncoding => TRANSFER_ENCODING,
            Self::Connection => CONNECTION,
            Self::KeepAlive => KEEP_ALIVE,
            Self::Location => LOCATION,
            Self::Unknown(value) => value,
        }
    }
}

impl std::fmt::Display for Header {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.value())
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Headers {
    headers: HashMap<Header, String>,
}

impl Hash for Headers {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        let mut map = BTreeMap::new();
        for (k, v) in &self.headers {
            map.insert(k, v);
        }
        for (k, v) in map {
            k.hash(state);
            v.hash(state);
        }
    }
}

impl Headers {
    pub(crate) fn common() -> AppResult<Self> {
        let mut headers = Self::default();
        headers.put(Header::UserAgent, USER_AGENT_HEADER.to_string());
        headers.put(Header::Connection, KEEP_ALIVE_VALUE.to_string());
        headers.put(Header::Accept, ACCEPT_VALUE.to_string());
        Ok(headers)
    }

    pub fn put(&mut self, header: Header, value: String) {
        self.headers.insert(header, value);
    }

    pub fn accept(&mut self, value: impl ToString) {
        self.put(Header::Accept, value.to_string());
    }

    pub fn host(&mut self, host: impl ToString) {
        self.put(Header::Host, host.to_string());
    }

    pub fn is_transfer_encoding_chunked(&self) -> bool {
        if let Some(enconding) = self.headers.get(&Header::TransferEncoding)
            && enconding.to_lowercase() == CHUNKED
        {
            true
        } else {
            false
        }
    }

    pub fn get_content_length(&self) -> Option<usize> {
        if let Some(len) = self.headers.get(&Header::ContentLength) {
            let len: usize = len.parse().ok()?;
            Some(len)
        } else {
            None
        }
    }

    pub fn iter(&self) -> HeadersIter<'_> {
        HeadersIter {
            inner: self.headers.iter(),
        }
    }

    pub(crate) fn keep_alive(&self) -> Option<KeepAlive> {
        self.headers
            .get(&Header::KeepAlive)
            .and_then(|v| KeepAlive::parse(v))
    }

    pub fn get_location(&self) -> Option<&str> {
        if let Some(location) = self.headers.get(&Header::Location) {
            Some(location.as_str())
        } else {
            None
        }
    }
}

impl std::iter::IntoIterator for Headers {
    type Item = (Header, String);

    type IntoIter = HeadersIntoIter;

    fn into_iter(self) -> Self::IntoIter {
        HeadersIntoIter {
            inner: self.headers.into_iter(),
        }
    }
}

pub struct HeadersIter<'a> {
    inner: std::collections::hash_map::Iter<'a, Header, String>,
}

impl<'a> Iterator for HeadersIter<'a> {
    type Item = (&'a Header, &'a String);

    fn next(&mut self) -> Option<Self::Item> {
        self.inner.next()
    }
}

pub struct HeadersIntoIter {
    inner: std::collections::hash_map::IntoIter<Header, String>,
}

impl Iterator for HeadersIntoIter {
    type Item = (Header, String);

    fn next(&mut self) -> Option<Self::Item> {
        self.inner.next()
    }
}

impl std::fmt::Display for Headers {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for (k, v) in self.headers.iter() {
            write!(f, "{}: {}\r\n", k, v)?;
        }
        if self.headers.is_empty() {
            write!(f, "\r\n")?;
        }
        Ok(())
    }
}
