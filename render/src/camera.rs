#[repr(C)]
#[derive(Copy, Clone, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct Globals {
    /// Current screen resolution in pixels
    pub(crate) resolution: [f32; 2],
    /// UI pixels to real ones scales
    pub(crate) scale: f32,
    pub _pad0: f32,
    /// X, Y scroll position
    pub scroll: [f32; 2],
    pub _pad1: [f32; 2],
}

impl Globals {
    pub fn new(width: f32, height: f32, scale: f32, scroll: [f32; 2]) -> Self {
        Self {
            resolution: [width, height],
            scale,
            _pad0: 0.0,
            scroll,
            _pad1: [0.0; 2],
        }
    }
}
