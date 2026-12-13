use crate::shapes::Rectangle;

#[derive(Clone, Debug)]
pub enum RenderRequest {
    Rectangle(Rectangle),
}
