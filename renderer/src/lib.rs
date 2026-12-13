use winit::event_loop::EventLoop;

use crate::app::App;

pub(crate) mod app;
mod camera;
pub mod event;
mod pipeline;
mod rect;
pub(crate) mod render_loop;
pub mod shapes;
pub(crate) mod state;
pub(crate) mod vertex;

pub fn run() -> anyhow::Result<()> {
    let event_loop = EventLoop::with_user_event().build()?;
    let mut app = App::new();
    event_loop.run_app(&mut app)?;
    Ok(())
}
