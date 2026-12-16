#[repr(C)]
#[derive(Copy, Clone, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct Vertex {
    position: [f32; 3],
    color: [f32; 3],
}

impl Vertex {
    pub(crate) fn new(position: [f32; 3], color: [f32; 3]) -> Self {
        Self { position, color }
    }

    pub(crate) fn desc() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: size_of::<Vertex>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &[
                wgpu::VertexAttribute {
                    offset: 0,
                    shader_location: 0,
                    format: wgpu::VertexFormat::Float32x3,
                },
                wgpu::VertexAttribute {
                    offset: size_of::<[f32; 3]>() as wgpu::BufferAddress,
                    shader_location: 1,
                    format: wgpu::VertexFormat::Float32x3,
                },
            ],
        }
    }
}

pub(crate) const INDICES: &[u16] = &[0, 1, 2, 0, 2, 3];

pub(crate) trait ToVertices {
    fn to_vertices(&self, width: f32, height: f32) -> Vec<Vertex>;
}

pub(crate) fn px_to_position(max: f32, px: f32) -> f32 {
    let center = max / 2.0;
    if px < center {
        (center - px) / center
    } else {
        -(px - center) / center
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_calc_position_from_pixels() {
        assert_eq!(px_to_position(200.0, 50.0), 0.5);
        assert_eq!(px_to_position(200.0, 150.0), -0.5);
    }
}
