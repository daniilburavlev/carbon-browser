use std::sync::Arc;

use parser::layout::LayoutBox;
use valo::{Context, DisplayList, FontCollection, Surface};
use winit::window::Window;

use crate::text::fonts;

pub(crate) struct State {
    pub(crate) window: Arc<Window>,
    pub(crate) surface: Surface,
    pub(crate) ctx: Context,
    pub(crate) layout_box: Option<LayoutBox>,
    pub(crate) fonts: FontCollection,
    pub(crate) scale_factor: f32,
}

impl State {
    pub(crate) fn new(window: Arc<Window>) -> Self {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let options = wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            ..Default::default()
        };
        let (adapter, device, queue) = pollster::block_on(valo::request_device(
            &instance,
            &options,
            valo::FeatureLevel::Compatibility,
        ))
        .unwrap_or_else(|no_device| panic!("{no_device}"));

        let size = window.inner_size();
        let scale_factor = window.scale_factor() as f32;
        let surface = Surface::new(
            &instance,
            &adapter,
            &device,
            window.clone(),
            [size.width, size.height],
        )
        .expect("new surface");

        let fonts = fonts();

        State {
            window: window.clone(),
            surface,
            ctx: Context::new(device, queue),
            layout_box: None,
            fonts,
            scale_factor,
        }
    }
}
