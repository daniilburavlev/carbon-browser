use dom::layout::DomLayout;

#[derive(Clone, Debug)]
pub enum RenderEvent {
    Render(DomLayout),
}

#[derive(Clone, Debug)]
pub enum AgentEvent {
    /// Resize in pixels: x, y
    Resize(f32, f32),
}
