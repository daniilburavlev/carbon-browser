use std::sync::Arc;

use parser::layout::PageLayout;
use valo::{Context, FontCollection, Surface};
use winit::window::Window;
use common::point::Point;
use crate::{page::Page, text::fonts};

pub(crate) struct State {
    pub(crate) window: Arc<Window>,
    pub(crate) surface: Surface,
    pub(crate) ctx: Context,
    pub(crate) page: Option<Page>,
    pub(crate) fonts: FontCollection,
    pub(crate) scale_factor: f32,
    pub(crate) cursor: Point,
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
            page: None,
            fonts,
            scale_factor,
            cursor: Point::default(),
        }
    }

    pub(crate) fn viewport(&self) -> (f32, f32) {
        let [width, height] = self.surface.size();
        (
            width as f32 / self.scale_factor,
            height as f32 / self.scale_factor,
        )
    }

    pub(crate) fn set_page(&mut self, layout: PageLayout) {
        let viewport = self.viewport();
        let mut page = Page::new(layout, viewport);
        page.rebuild(&mut self.fonts, self.scale_factor);
        self.page = Some(page);
    }

    pub(crate) fn set_cursor(&mut self, point: Point) {
        self.cursor = point;
    }

    pub(crate) fn click(&mut self) {
        if let Some(page) = self.page.as_ref() {
            page.click(self.cursor);
        }
    }
}
