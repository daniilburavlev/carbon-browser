use common::{AppResult, error::AppError};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, BufReader};

use crate::client::{
    HttpResRead,
    headers::{Header, Headers},
    method::Method,
    request::Request,
    status_code::StatusCode,
};

#[derive(Clone, Debug)]
pub struct Response {
    pub status_code: StatusCode,
    pub headers: Headers,
    pub body: Vec<u8>,
}

impl Response {
    pub fn redirect(&self) -> AppResult<Option<Request>> {
        if self.status_code.is_redirect()
            && let Some(location) = self.headers.get_location()
        {
            Ok(Some(Request::new(
                location,
                Method::Get,
                Headers::default(),
                None,
            )?))
        } else {
            Ok(None)
        }
    }

    pub fn get_body_text(&self) -> String {
        String::from_utf8_lossy(&self.body).to_string()
    }
}

impl HttpResRead for Response {
    async fn read<R>(r: &mut BufReader<R>) -> AppResult<Self>
    where
        R: AsyncReadExt + Unpin,
    {
        let mut start_line = String::new();
        r.read_line(&mut start_line).await?;
        let status_code = parse_status_code(&start_line)?;
        let mut headers = Headers::default();
        loop {
            let mut line = String::new();
            let n = r.read_line(&mut line).await?;
            if n == 0 || line == "\r\n" || line == "\n" {
                break;
            }
            if let Some((header, value)) = parse_header_line(&line) {
                headers.put(header, value);
            }
        }
        let mut body = vec![];
        if let Some(len) = headers.get_content_length() {
            body.resize(len, 0);
            r.read_exact(&mut body).await?;
        } else if headers.is_transfer_encoding_chunked() {
            read_chunked_body(r, &mut body).await?;
        }
        Ok(Self {
            status_code,
            headers,
            body,
        })
    }
}

fn parse_status_code(line: &str) -> AppResult<StatusCode> {
    let parts: Vec<&str> = line.splitn(3, ' ').collect();
    if parts.len() != 3 {
        return Err(AppError::invalid_argument(
            "invalid HTTP Response start line",
        ));
    }
    StatusCode::parse(parts[1])
}

fn parse_header_line(header: &str) -> Option<(Header, String)> {
    let (key, value) = header.split_once(':')?;
    if key.is_empty() || value.is_empty() {
        return None;
    }
    Some((Header::parse(key), value.trim().to_string()))
}

async fn read_chunked_body<R: AsyncBufReadExt + Unpin>(
    r: &mut R,
    body: &mut Vec<u8>,
) -> AppResult<()> {
    loop {
        let mut size_line = String::new();
        r.read_line(&mut size_line).await?;

        let size_str = size_line.trim().split(';').next().unwrap_or("0");
        let size = usize::from_str_radix(size_str, 16).unwrap_or(0);

        if size == 0 {
            let mut trailer = String::new();
            loop {
                trailer.clear();
                let n = r.read_line(&mut trailer).await?;
                if n == 0 || trailer == "\r\n" || trailer == "\n" {
                    break;
                }
            }
            break;
        }
        let mut chunk = vec![0u8; size];
        r.read_exact(&mut chunk).await?;
        body.extend_from_slice(&chunk);

        let mut crlf = [0u8; 2];
        r.read_exact(&mut crlf).await?;
    }
    Ok(())
}
