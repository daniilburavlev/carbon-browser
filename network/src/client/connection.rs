use std::{
    net::SocketAddr,
    sync::{
        Arc,
        atomic::{AtomicI32, Ordering::Relaxed},
    },
};

use common::{AppResult, error::AppError};
use tokio::{io::BufReader, net::TcpStream, sync::Mutex};
use tokio_rustls::{TlsConnector, client::TlsStream, rustls::pki_types::ServerName};

use crate::{
    client::{HttpReqWrite, HttpResRead, request::Request, response::Response},
    url::{Url, schema::Schema},
};

enum Stream {
    Tcp(Box<BufReader<TcpStream>>),
    Tls(Box<BufReader<TlsStream<TcpStream>>>),
}

impl Stream {
    async fn write(&mut self, request: &Request) -> AppResult<()> {
        match self {
            Self::Tcp(tcp) => request.write(tcp).await,
            Self::Tls(tls) => request.write(tls).await,
        }
    }

    async fn read(&mut self) -> AppResult<Response> {
        match self {
            Self::Tcp(tcp) => Response::read(tcp).await,
            Self::Tls(tls) => Response::read(tls).await,
        }
    }
}

#[derive(Clone)]
pub(crate) struct Connection {
    addr: SocketAddr,
    stream: Arc<Mutex<Stream>>,
    max: Arc<AtomicI32>,
}

impl Connection {
    pub(crate) async fn connect(
        connector: &TlsConnector,
        url: &Url,
        addr: SocketAddr,
    ) -> AppResult<Self> {
        match url.schema() {
            Some(Schema::Http) | None => Self::tcp(addr).await,
            Some(Schema::Https) => {
                let domain = url.host().cloned().unwrap_or_default();
                Self::tls(connector, domain, addr).await
            }
            _ => Err(AppError::invalid_argument("invalid connection type")),
        }
    }

    async fn tcp(addr: SocketAddr) -> AppResult<Self> {
        let stream = TcpStream::connect(addr).await?;
        let stream = Stream::Tcp(Box::new(BufReader::new(stream)));
        Ok(Connection {
            addr,
            stream: Arc::new(Mutex::new(stream)),
            max: Arc::new(AtomicI32::new(-1)),
        })
    }

    async fn tls(connector: &TlsConnector, domain: String, addr: SocketAddr) -> AppResult<Self> {
        let stream = TcpStream::connect(addr).await?;
        let domain = ServerName::try_from(domain).map_err(|e| AppError::IO(e.to_string()))?;
        let stream = connector.connect(domain, stream).await?;
        let stream = Stream::Tls(Box::new(BufReader::new(stream)));
        Ok(Self {
            addr,
            stream: Arc::new(Mutex::new(stream)),
            max: Arc::new(AtomicI32::new(-1)),
        })
    }

    pub fn addr(&self) -> SocketAddr {
        self.addr
    }

    pub fn limit(&self, max: i32) {
        self.max.swap(max, Relaxed);
    }

    pub async fn write(&self, request: &Request) -> AppResult<()> {
        let mut w = self.stream.lock().await;
        w.write(request).await
    }

    pub async fn read(&self) -> AppResult<Response> {
        if self.max.load(Relaxed) == 0 {
            return Err(AppError::io("connection closed"));
        }
        let mut w = self.stream.lock().await;
        w.read().await
    }
}
