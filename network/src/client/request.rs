use crate::url::TryIntoUrl;
use crate::{
    client::{HttpReqWrite, headers::Headers, method::Method},
    url::Url,
};
use common::AppResult;
use tokio::io::AsyncWriteExt;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Request {
    pub method: Method,
    url: Url,
    headers: Headers,
    body: Option<Box<[u8]>>,
}

impl Request {
    pub fn new(
        url: impl TryIntoUrl,
        method: Method,
        req_headers: Headers,
        body: Option<Box<[u8]>>,
    ) -> AppResult<Self> {
        let url = url.try_into_url()?;
        let mut headers = Headers::common()?;
        if let Some(host) = url.host() {
            headers.host(host);
        }
        for (k, v) in req_headers {
            headers.put(k, v);
        }
        Ok(Self {
            method,
            url,
            headers,
            body,
        })
    }

    pub fn get(url: impl TryIntoUrl, headers: Headers) -> AppResult<Self> {
        Self::new(url, Method::Get, headers, None)
    }

    pub fn url(&self) -> &Url {
        &self.url
    }
}

impl HttpReqWrite for Request {
    async fn write<W>(&self, w: &mut W) -> common::AppResult<()>
    where
        W: AsyncWriteExt + Unpin,
    {
        let path = if let Some(path) = &self.url.path() {
            path.as_str()
        } else {
            "/"
        };
        let header = format!("{} {} HTTP/1.1\r\n{}\r\n", self.method, path, self.headers);
        w.write_all(header.as_bytes()).await?;
        if let Some(body) = &self.body {
            w.write_all(body).await?;
        }
        Ok(())
    }
}
