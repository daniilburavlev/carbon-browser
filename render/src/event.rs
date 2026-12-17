use dom::layout::DomLayout;

#[derive(Clone, Debug)]
pub enum RenderEvent {
    Render(DomLayout),
}
