use winit::event_loop::{EventLoop, EventLoopProxy};

use crate::{app::App, event::RenderEvent};

pub struct RenderLoop {
    event_loop: EventLoop<RenderEvent>,
}

impl RenderLoop {
    pub fn new() -> Self {
        let event_loop = EventLoop::with_user_event()
            .build()
            .expect("init new event_loop");
        Self { event_loop }
    }

    pub fn split(&self) -> (RenderLoopTx, RenderLoopRx) {
        let proxy = self.event_loop.create_proxy();
        let tx = RenderLoopTx::new(proxy);
        let rx = RenderLoopRx::new();

        (tx, rx)
    }

    pub fn run(self) {
        let mut app = App::default();
        self.event_loop.run_app(&mut app).expect("app run");
    }
}

impl Default for RenderLoop {
    fn default() -> Self {
        Self::new()
    }
}

pub struct RenderLoopTx {
    proxy: EventLoopProxy<RenderEvent>,
}

impl RenderLoopTx {
    fn new(proxy: EventLoopProxy<RenderEvent>) -> Self {
        Self { proxy }
    }

    pub fn send(&mut self, event: RenderEvent) -> anyhow::Result<()> {
        let _ = self.proxy.send_event(event);
        Ok(())
    }
}

pub struct RenderLoopRx {}

impl RenderLoopRx {
    fn new() -> Self {
        Self {}
    }
}
