use std::net::SocketAddr;
use std::sync::Arc;

use cache::{Cache, Ref};
use common::{AppResult, error::AppError};
use tokio::io::{AsyncReadExt, AsyncWriteExt, BufReader};
use tokio_rustls::TlsConnector;
use tokio_rustls::rustls::{ClientConfig, RootCertStore};

use crate::client::headers::Headers;
use crate::url::TryIntoUrl;
use crate::{
    client::{connection::Connection, method::Method, request::Request, response::Response},
    url::Url,
};

mod connection;
pub mod headers;
pub(crate) mod keep_alive;
pub mod method;
pub mod request;
pub mod response;
pub mod status_code;

const DNS_TTL_SECS: i64 = 60 * 60;
const TIMEOUT: i32 = 60;
const GET_TTL: i64 = 30;
const MAX_REDIRECTS: usize = 256;

pub struct Client {
    addresses: Cache<String, Vec<SocketAddr>>,
    connections: Cache<SocketAddr, Connection>,
    responses: Cache<Request, Response>,
    connector: TlsConnector,
}

impl Client {
    pub fn new() -> Self {
        let mut root_cert_store = RootCertStore::empty();
        root_cert_store.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
        let config = ClientConfig::builder()
            .with_root_certificates(root_cert_store)
            .with_no_client_auth();
        let connector = TlsConnector::from(Arc::new(config));
        Self {
            addresses: Cache::new(),
            connections: Cache::new(),
            responses: Cache::new(),
            connector,
        }
    }

    pub async fn request(&mut self, mut request: Request) -> AppResult<Response> {
        let mut redirects = MAX_REDIRECTS;
        let (response, cache) = loop {
            if redirects == 0 {
                return Err(AppError::io("MAXREDIRECTS"));
            }
            let cache = matches!(request.method, Method::Get);
            if cache && let Some(response) = self.responses.get(&request) {
                return Ok(response.0.clone());
            }
            let connection = self.connection(request.url()).await?;
            connection.write(&request).await?;
            let response = connection.read().await?;
            self.cache_connection(&response, connection);
            if let Some(redirect) = response.redirect()? {
                request = redirect;
                redirects -= 1;
            } else {
                break (response, cache);
            }
        };
        if cache {
            self.responses
                .set(request.clone(), response.clone(), GET_TTL);
        }
        Ok(response)
    }

    pub async fn get(&mut self, url: impl TryIntoUrl, headers: Headers) -> AppResult<Response> {
        self.request(Request::new(url, Method::Get, headers, None)?)
            .await
    }

    fn cache_connection(&self, response: &Response, connection: Connection) {
        if let Some(keep_alive) = response.headers.keep_alive() {
            let timeout = if keep_alive.timeout < 0 {
                TIMEOUT
            } else {
                keep_alive.timeout
            } as i64;
            connection.limit(keep_alive.max);
            self.connections.set(connection.addr(), connection, timeout);
        }
    }

    async fn resolve_domain(&self, url: &Url) -> AppResult<Ref<'_, String, Vec<SocketAddr>>> {
        let Some(host) = url.host_port() else {
            return Err(AppError::invalid_argument("invalid URL: NXHOST"));
        };
        if let Some(addrs) = self.addresses.get(&host) {
            return Ok(addrs);
        }
        let addrs: Vec<SocketAddr> = match host.parse::<SocketAddr>() {
            Ok(addr) => vec![addr],
            Err(_) => tokio::net::lookup_host(&host).await?.collect(),
        };
        self.addresses.set(host.to_string(), addrs, DNS_TTL_SECS);
        self.addresses
            .get(&host)
            .ok_or(AppError::invalid_argument("NOTRESOLVED"))
    }

    async fn connection(&self, url: &Url) -> AppResult<Connection> {
        let addrs = self.resolve_domain(url).await?;
        for addr in addrs.value().0.iter() {
            if let Some(connection) = self.connections.get(addr) {
                return Ok(connection.value().0.clone());
            }
        }
        let mut connection = None::<Connection>;
        for addr in addrs.value().0.iter() {
            match Connection::connect(&self.connector, url, *addr).await {
                Ok(conn) => connection = Some(conn),
                Err(e) => tracing::warn!("{}", e),
            }
        }
        drop(addrs);
        connection.ok_or(AppError::invalid_state("CANNOTCONNECT"))
    }
}

impl Default for Client {
    fn default() -> Self {
        Self::new()
    }
}

pub(crate) trait HttpReqWrite {
    async fn write<W>(&self, w: &mut W) -> AppResult<()>
    where
        W: AsyncWriteExt + Unpin;
}

pub(crate) trait HttpResRead: Sized {
    async fn read<R>(r: &mut BufReader<R>) -> AppResult<Self>
    where
        R: AsyncReadExt + Unpin;
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use tokio::{net::TcpListener, sync::oneshot::Receiver, task::JoinHandle};

    use crate::client::{headers::Headers, method::Method, status_code::StatusCode};

    use super::*;

    #[tokio::test]
    async fn test_localhost_8080() {
        let response = String::from(
            "HTTP/1.1 200 OK\r\nContent-Length: 12\r\nContent-Type: text/plain\r\n\r\nHello, World",
        );
        let (handler, port, rx) = run_server(response);
        tokio::time::timeout(Duration::from_secs(10), rx)
            .await
            .unwrap()
            .unwrap();
        let mut client = Client::default();
        let response = client
            .request(
                Request::new(
                    format!("http://127.0.0.1:{}", port),
                    Method::Get,
                    Headers::default(),
                    None,
                )
                .unwrap(),
            )
            .await
            .unwrap();
        handler.await.unwrap();
        assert_eq!(response.status_code, StatusCode::Ok);
        assert_eq!(response.body, b"Hello, World");
    }

    #[tokio::test]
    async fn test_redirect() {
        let response = String::from(
            "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: 12\r\n\r\nHello, World",
        );
        let (target_handler, target_port, target_rx) = run_server(response);
        let response = format!(
            "HTTP/1.1 301 Moved Permanently\r\nLocation: http://127.0.0.1:{}\r\n\r\n",
            target_port
        );
        let (handler, port, rx) = run_server(response);
        target_rx.await.unwrap();
        rx.await.unwrap();
        let mut client = Client::default();
        let response = client
            .request(
                Request::new(
                    format!("http://127.0.0.1:{port}"),
                    Method::Get,
                    Headers::default(),
                    None,
                )
                .unwrap(),
            )
            .await
            .unwrap();
        target_handler.await.unwrap();
        handler.await.unwrap();
        assert_eq!(response.status_code, StatusCode::Ok);
        assert_eq!(response.body, b"Hello, World");
    }

    #[tokio::test]
    async fn test_cache() {
        let response = String::from(
            "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: 12\r\n\r\nHello, World",
        );
        let (handler, port, rx) = run_server(response);
        rx.await.unwrap();
        let mut client = Client::default();
        for _ in 0..2 {
            let response = client
                .request(
                    Request::new(
                        format!("http://127.0.0.1:{port}"),
                        Method::Get,
                        Headers::default(),
                        None,
                    )
                    .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(response.status_code, StatusCode::Ok);
            assert_eq!(response.body, b"Hello, World");
        }
        handler.await.unwrap();
    }

    fn run_server(response: String) -> (JoinHandle<()>, u16, Receiver<()>) {
        let port: u16 = rand::random_range(8000..9000);
        let (tx, rx) = tokio::sync::oneshot::channel();
        let handler = tokio::spawn(async move {
            let listener = TcpListener::bind(format!("127.0.0.1:{}", port))
                .await
                .unwrap();
            tx.send(()).unwrap();
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut buff = vec![0u8; 4096];
            let _ = socket.read(&mut buff).await.unwrap();
            socket.write_all(response.as_bytes()).await.unwrap();
        });
        (handler, port, rx)
    }
}
