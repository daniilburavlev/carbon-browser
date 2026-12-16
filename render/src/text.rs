use glyphon::{
    Attrs, Cache, Color, FontSystem, Metrics, Resolution, SwashCache, TextArea, TextAtlas,
    TextBounds, TextRenderer, Viewport,
};
use wgpu::MultisampleState;

pub(crate) struct TextState {
    pub(crate) font_system: FontSystem,
    pub(crate) swash_cache: SwashCache,
    pub(crate) viewport: Viewport,
    pub(crate) atlas: TextAtlas,
    pub(crate) text_renderer: TextRenderer,
    pub(crate) text_buffers: Vec<glyphon::Buffer>,
}

impl TextState {
    pub(crate) fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        surface_format: wgpu::TextureFormat,
    ) -> Self {
        let font_system = FontSystem::new();
        let swash_cache = SwashCache::new();
        let cache = Cache::new(device);
        let viewport = Viewport::new(device, &cache);
        let mut atlas = TextAtlas::new(device, queue, &cache, surface_format);
        let text_renderer =
            TextRenderer::new(&mut atlas, device, MultisampleState::default(), None);

        Self {
            font_system,
            swash_cache,
            viewport,
            atlas,
            text_renderer,
            text_buffers: vec![],
        }
    }

    pub(crate) fn add_text(&mut self, text: &str) {
        let mut buffer = glyphon::Buffer::new(&mut self.font_system, Metrics::new(30.0, 42.0));
        buffer.set_size(Some(160.0), Some(200.0));

        buffer.set_text(
            "Some long visible text render",
            &Attrs::new().family(glyphon::Family::SansSerif),
            glyphon::Shaping::Advanced,
            None,
        );
        buffer.shape_until_scroll(&mut self.font_system, false);
        self.text_buffers.push(buffer);
    }

    pub(crate) fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        resolution: Resolution,
        scroll_y: f32,
    ) {
        self.viewport.update(queue, resolution);
        for buffer in &self.text_buffers {
            self.text_renderer
                .prepare(
                    device,
                    queue,
                    &mut self.font_system,
                    &mut self.atlas,
                    &self.viewport,
                    [TextArea {
                        buffer,
                        left: 10.0,
                        top: 100.0 - scroll_y,
                        scale: 1.0,
                        bounds: TextBounds {
                            left: 0,
                            top: 0,
                            right: 600,
                            bottom: 1600,
                        },
                        default_color: Color::rgb(0, 0, 0),
                        custom_glyphs: &[],
                    }],
                    &mut self.swash_cache,
                )
                .unwrap();
        }
    }

    pub(crate) fn render(&mut self, pass: &mut wgpu::RenderPass<'_>) {
        match self.text_renderer.render(&self.atlas, &self.viewport, pass) {
            Ok(_) => tracing::info!("text rendered"),
            Err(e) => tracing::error!("text render failed: {e}"),
        }
    }
}
