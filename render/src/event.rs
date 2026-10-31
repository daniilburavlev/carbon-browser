use parser::layout::PageLayout;

pub enum RenderEvent {
    Render(PageLayout),
}
