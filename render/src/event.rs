use parser::layout::LayoutBox;

pub enum RenderEvent {
    Render(LayoutBox),
}
