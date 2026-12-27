use std::sync::mpsc::{self, Receiver};

use common::{AppResult, error::AppError};
use winit::event_loop::{EventLoop, EventLoopProxy};

use crate::{
    app::App,
    event::{AgentEvent, RenderEvent},
};

pub struct RenderTx {
    proxy: EventLoopProxy<RenderEvent>,
}

impl RenderTx {
    pub fn send(&mut self, event: RenderEvent) -> AppResult<()> {
        self.proxy
            .send_event(event)
            .map_err(|e| AppError::InvalidState(e.to_string()))?;
        Ok(())
    }
}

pub struct RenderRx {
    rx: Receiver<AgentEvent>,
}

impl RenderRx {
    pub fn recv(&mut self) -> AppResult<AgentEvent> {
        let event = self
            .rx
            .recv()
            .map_err(|e| AppError::InvalidState(e.to_string()))?;
        Ok(event)
    }
}

pub struct RenderLoop {
    app: App,
    event_loop: EventLoop<RenderEvent>,
    rx: Option<Receiver<AgentEvent>>,
}

impl RenderLoop {
    pub fn new() -> AppResult<Self> {
        let event_loop = EventLoop::with_user_event()
            .build()
            .map_err(|e| AppError::InvalidState(e.to_string()))?;
        let (tx, rx) = mpsc::channel();
        let app = App::new(tx);
        Ok(Self {
            app,
            event_loop,
            rx: Some(rx),
        })
    }

    pub fn split(&mut self) -> AppResult<(RenderTx, RenderRx)> {
        let proxy = self.event_loop.create_proxy();
        Ok((
            RenderTx { proxy },
            RenderRx {
                rx: self.rx.take().ok_or(AppError::invalid_state(
                    "only one receiver can exist at time",
                ))?,
            },
        ))
    }

    pub fn run(self) -> AppResult<()> {
        let event_loop = self.event_loop;
        let mut app = self.app;
        event_loop
            .run_app(&mut app)
            .map_err(|e| AppError::InvalidState(e.to_string()))?;
        Ok(())
    }
}
