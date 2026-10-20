use std::{
    net::SocketAddr,
    sync::{
        Arc,
        atomic::{AtomicI32, Ordering::Relaxed},
    },
};

use common::{AppResult, error::AppError};
use tokio::{io::BufReader, net::TcpStream, sync::Mutex};

use crate::client::{HttpReqWrite, HttpResRead, request::Request, response::Response};

enum Stream {
    Tcp(BufReader<TcpStream>),
}

impl Stream {
    async fn write(&mut self, request: &Request) -> AppResult<()> {
        match self {
            Self::Tcp(tcp) => request.write(tcp).await,
        }
    }

    async fn read(&mut self) -> AppResult<Response> {
        match self {
            Self::Tcp(tcp) => Response::read(tcp).await,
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
    pub async fn connect(addr: SocketAddr) -> AppResult<Self> {
        let stream = TcpStream::connect(addr).await?;
        let stream = Stream::Tcp(BufReader::new(stream));
        Ok(Connection {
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
