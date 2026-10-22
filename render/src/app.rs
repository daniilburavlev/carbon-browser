use std::sync::Arc;

use valo::Color;
use winit::{
    application::ApplicationHandler,
    event::WindowEvent,
    event_loop::ActiveEventLoop,
    window::{Window, WindowId},
};

use crate::{command::build_display_list, event::RenderEvent, state::State};

#[derive(Default)]
pub(crate) struct App {
    state: Option<State>,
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
            WindowEvent::Resized(size) => state.surface.resize([size.width, size.height]),
            WindowEvent::RedrawRequested => {
                if let Some(dl) = &state.dl
                    && let Ok(frame) = state.surface.acquire()
                {
                    state.ctx.render(dl, &frame.target(Some(Color::WHITE)));
                    state.ctx.present(frame);
                }
            }
            _ => {}
        }
    }

    fn user_event(&mut self, _event_loop: &ActiveEventLoop, event: RenderEvent) {
        let RenderEvent::Render(commands) = event;
        if let Some(state) = self.state.as_mut() {
            let fonts = &mut state.fonts;
            let width = state.surface.size()[0] as f32;
            let dl = build_display_list(&commands, fonts, state.scale_factor);
            state.dl = Some(dl);
            state.window.request_redraw();
        }
    }
}
