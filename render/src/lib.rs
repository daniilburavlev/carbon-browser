use winit::event_loop::EventLoop;

use crate::app::App;

pub(crate) mod app;
mod camera;
pub(crate) mod draw;
pub mod event;
mod pipeline;
pub mod render_loop;
pub(crate) mod state;
pub(crate) mod text;

pub use render_loop::{RenderLoop, RenderRx, RenderTx};
pub use text::FontMetricsProvider;

pub fn run() -> anyhow::Result<()> {
    let event_loop = EventLoop::with_user_event().build()?;
    let mut app = App::new();
    event_loop.create_proxy();
    event_loop.run_app(&mut app)?;
    Ok(())
}
