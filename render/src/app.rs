use common::AppResult;
use dom::{
    css::{Color, Value},
    layout::{DomLayout, LayoutBox, NodeId, PageLayout},
    style::StyledNode,
};
use std::sync::{Arc, mpsc::Sender};
use winit::{
    application::ApplicationHandler,
    event::{KeyEvent, WindowEvent},
    event_loop::ActiveEventLoop,
    keyboard::PhysicalKey,
    window::Window,
};

use crate::{draw::rect::Rect, event::RenderEvent, state::State};
use crate::{event::AgentEvent, text::TextAttrs};

pub(crate) struct App {
    state: Option<State>,
    tx: Sender<AgentEvent>,
}

impl App {
    pub fn new(tx: Sender<AgentEvent>) -> Self {
        Self { state: None, tx }
    }

    fn handle_layout(&mut self, layout: DomLayout) -> AppResult<()> {
        let mut rects = vec![];
        let mut texts = vec![];
        let page_layout = layout.lock()?;
        self.render_layout(&mut rects, &mut texts, &page_layout, page_layout.root());
        let content_height = rects
            .iter()
            .map(|rect| rect.bottom())
            .reduce(f32::max)
            .unwrap_or_default();
        if let Some(state) = self.state.as_mut() {
            state.set_rects(&rects, content_height);
            state.set_texts(&texts);
        }
        Ok(())
    }

    fn render_layout<'a>(
        &mut self,
        rects: &mut Vec<Rect>,
        texts: &mut Vec<(&'a str, TextAttrs)>,
        page_layout: &'a PageLayout,
        id: NodeId,
    ) {
        let Some(layout_box) = page_layout.get(id) else {
            return;
        };
        self.render_background(rects, layout_box);
        self.render_borders(rects, layout_box);
        self.render_text(texts, layout_box);
        for &child in page_layout.children(id) {
            self.render_layout(rects, texts, page_layout, child);
        }
    }

    fn render_background(&mut self, rects: &mut Vec<Rect>, layout_box: &LayoutBox) {
        let rect = layout_box.dimensions.padding_box();
        if let Some(color) = background_color(layout_box) {
            let rect = Rect::new(
                [rect.x, rect.y],
                [rect.width, rect.height],
                color.as_linear_rgba(),
            );
            rects.push(rect);
        }
    }

    fn render_borders(&mut self, rects: &mut Vec<Rect>, layout_box: &LayoutBox) {
        let Some(color) = border_color(layout_box) else {
            return;
        };
        let d = &layout_box.dimensions;
        let border_box = d.border_box();

        // left edge
        let rect = Rect::new(
            [border_box.x, border_box.y],
            [d.border.left, border_box.height],
            color.as_linear_rgba(),
        );
        rects.push(rect);

        // right edge
        let rect = Rect::new(
            [
                border_box.x + border_box.width - d.border.right,
                border_box.y,
            ],
            [d.border.right, border_box.height],
            color.as_linear_rgba(),
        );
        rects.push(rect);

        // top edge
        let rect = Rect::new(
            [border_box.y, border_box.y],
            [border_box.width, d.border.top],
            color.as_linear_rgba(),
        );
        rects.push(rect);

        // bottom edge
        let rect = Rect::new(
            [
                border_box.x,
                border_box.y + border_box.height - d.border.bottom,
            ],
            [border_box.width, d.border.bottom],
            color.as_linear_rgba(),
        );
        rects.push(rect);
    }

    fn render_text<'a>(
        &mut self,
        texts: &mut Vec<(&'a str, TextAttrs)>,
        layout_box: &'a LayoutBox,
    ) {
        for fragment in &layout_box.fragments {
            texts.push((
                &fragment.text,
                TextAttrs {
                    x: fragment.x,
                    y: fragment.baseline,
                    width: fragment.width,
                    font_size: fragment.font_size,
                    line_height: fragment.font_size * 1.2,
                    face: fragment.face,
                    color: glyphon::Color::rgba(
                        fragment.color.r,
                        fragment.color.g,
                        fragment.color.b,
                        fragment.color.a,
                    ),
                },
            ));
        }
    }

    fn new_event(&mut self, event: AgentEvent) {
        if let Err(e) = self.tx.send(event) {
            tracing::error!("cannot send event: {e}");
        }
    }
}

impl ApplicationHandler<RenderEvent> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        let window_attributes = Window::default_attributes();
        let window = Arc::new(event_loop.create_window(window_attributes).unwrap());
        self.state = Some(pollster::block_on(State::new(window)).unwrap());
    }

    fn user_event(&mut self, _event_loop: &ActiveEventLoop, event: RenderEvent) {
        match event {
            RenderEvent::Render(layout) => {
                if let Err(e) = self.handle_layout(layout) {
                    tracing::error!("{e}");
                }
            }
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: winit::window::WindowId,
        event: WindowEvent,
    ) {
        let state = match &mut self.state {
            Some(canvas) => canvas,
            None => return,
        };

        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                state.resize(size.width, size.height);
                self.new_event(AgentEvent::Resize(size.width as f32, size.height as f32));
            }
            WindowEvent::RedrawRequested => {
                state.update();
                if let Err(e) = state.render() {
                    tracing::error!("{e}");
                    event_loop.exit();
                }
            }
            WindowEvent::KeyboardInput {
                event:
                    KeyEvent {
                        physical_key: PhysicalKey::Code(code),
                        state: key_state,
                        ..
                    },
                ..
            } => state.handle_key(event_loop, code, key_state.is_pressed()),
            _ => {}
        }
    }
}

fn background_color(layout_box: &LayoutBox) -> Option<Color> {
    let style = layout_box.styled_node()?;
    color_property(style, &["background-color", "background"])
}

fn border_color(layout_box: &LayoutBox) -> Option<Color> {
    let b = &layout_box.dimensions.border;
    if b.left == 0.0 && b.right == 0.0 && b.top == 0.0 && b.bottom == 0.0 {
        return None;
    }
    let style = layout_box.styled_node()?;
    color_property(style, &["border-color", "border-top-color", "color"]).or(Some(Color::BLACK))
}

fn color_property(style: &StyledNode, names: &[&str]) -> Option<Color> {
    for name in names {
        if let Some(Value::ColorValue(c)) = style.value(name) {
            return Some(c);
        }
    }
    None
}
