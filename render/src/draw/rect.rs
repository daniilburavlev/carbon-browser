use crate::draw::color::Color;

pub(crate) const QUAD_INDICES: &[u16] = &[0, 1, 2, 0, 2, 3];

#[repr(C)]
#[derive(Copy, Clone, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Rect {
    pos: [f32; 2],
    size: [f32; 2],
    color: [f32; 4],
}

impl Rect {
    pub fn new(pos: [f32; 2], size: [f32; 2], color: [f32; 4]) -> Self {
        Self { pos, size, color }
    }
}

impl Default for Rect {
    fn default() -> Self {
        Self {
            pos: [0.0; 2],
            size: [0.0; 2],
            color: [1.0, 1.0, 1.0, 1.0],
        }
    }
}
