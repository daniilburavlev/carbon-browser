use common::{AppResult, error::AppError};
use winit::event_loop::{EventLoop, EventLoopProxy};

use crate::{app::App, event::RenderEvent};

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

pub struct RenderRx {}

pub struct RenderLoop {
    app: App,
    event_loop: EventLoop<RenderEvent>,
}

impl RenderLoop {
    pub fn new() -> AppResult<Self> {
        let event_loop = EventLoop::with_user_event()
            .build()
            .map_err(|e| AppError::InvalidState(e.to_string()))?;
        let app = App::new();
        Ok(Self { app, event_loop })
    }

    pub fn split(&mut self) -> AppResult<(RenderTx, RenderRx)> {
        let proxy = self.event_loop.create_proxy();
        Ok((RenderTx { proxy }, RenderRx {}))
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
