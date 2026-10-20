use crate::command::DisplayCommand;

pub enum RenderEvent {
    Render(Vec<DisplayCommand>),
}
