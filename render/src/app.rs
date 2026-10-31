use std::sync::Arc;

use crate::{
    event::RenderEvent,
    page::{LINE, Page},
    state::State,
};
use common::point::Point;
use valo::Color;
use winit::dpi::PhysicalPosition;
use winit::{
    application::ApplicationHandler,
    event::{ElementState, KeyEvent, MouseScrollDelta, WindowEvent},
    event_loop::ActiveEventLoop,
    keyboard::{Key, NamedKey},
    window::{Window, WindowId},
};

#[derive(Default)]
pub(crate) struct App {
    state: Option<State>,
}

impl App {
    fn handle_cursor_moved(&mut self, position: PhysicalPosition<f64>) {
        if let Some(state) = self.state.as_mut() {
            state.set_cursor(Point::new(position.x as f32, position.y as f32));
        }
    }

    fn handle_click(&mut self) {
        if let Some(state) = self.state.as_mut() {
            tracing::info!("clicked, {:?}", state.cursor);
            state.click();
        }
    }
}

impl ApplicationHandler<RenderEvent> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.state.is_some() {
            return;
        }
        let window = Arc::new(
            event_loop
                .create_window(
                    Window::default_attributes()
                        .with_title("carbon")
                        .with_inner_size(winit::dpi::LogicalSize::new(900.0, 600.0)),
                )
                .expect("create window"),
        );
        self.state = Some(State::new(window.clone()));
        window.request_redraw();
        window.scale_factor();
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        let Some(state) = self.state.as_mut() else {
            return;
        };
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                state.surface.resize([size.width, size.height]);
                let viewport = state.viewport();
                if let Some(page) = state.page.as_mut() {
                    page.set_viewport(viewport);
                }
                state.window.request_redraw();
            }

            WindowEvent::RedrawRequested => {
                let frame = state.page.as_mut().and_then(|page| page.display_list());
                if let (Some(dl), Ok(surface)) = (frame, state.surface.acquire()) {
                    state.ctx.render(&dl, &surface.target(Some(Color::WHITE)));
                    state.ctx.present(surface);
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let (dx, dy) = match delta {
                    MouseScrollDelta::LineDelta(x, y) => (x * LINE, y * LINE),
                    MouseScrollDelta::PixelDelta(pos) => (pos.x as f32, pos.y as f32),
                };
                scrolled(state, |page| page.scroll_by(-dx, -dy));
            }
            WindowEvent::KeyboardInput {
                event,
                is_synthetic: false,
                ..
            } => {
                scrolled(state, |page| scroll_with_key(page, &event));
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.handle_cursor_moved(position);
            }
            WindowEvent::MouseInput { .. } => {
                self.handle_click();
            }
            _ => {}
        }
    }

    fn user_event(&mut self, _event_loop: &ActiveEventLoop, event: RenderEvent) {
        let RenderEvent::Render(layout_box) = event;
        if let Some(state) = self.state.as_mut() {
            state.set_page(layout_box);
            state.window.request_redraw();
        }
    }
}

fn scrolled(state: &mut State, scroll: impl FnOnce(&mut Page) -> bool) {
    let Some(page) = state.page.as_mut() else {
        return;
    };
    if scroll(page) {
        state.window.request_redraw();
    }
}

fn scroll_with_key(page: &mut Page, event: &KeyEvent) -> bool {
    if event.state != ElementState::Pressed {
        return false;
    }
    match &event.logical_key {
        Key::Named(NamedKey::ArrowDown) => page.move_down(),
        Key::Named(NamedKey::ArrowUp) => page.move_up(),
        Key::Named(NamedKey::ArrowRight) => page.move_right(),
        Key::Named(NamedKey::ArrowLeft) => page.move_left(),
        _ => false,
    }
}
