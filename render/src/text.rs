use glyphon::{
    Attrs, Cache, Color, FontSystem, Metrics, Resolution, SwashCache, TextArea, TextAtlas,
    TextRenderer, Viewport,
};
use wgpu::MultisampleState;

#[derive(Clone, Copy, Debug)]
pub struct TextAttrs {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub font_size: f32,
    pub line_height: f32,
    pub color: Color,
}

impl TextAttrs {
    fn bounds(self, scroll_y: f32) -> glyphon::TextBounds {
        let left = self.x;
        let top = self.y - scroll_y;
        let right = self.x + self.width;
        let bottom = top + self.height;
        glyphon::TextBounds {
            left: left as i32,
            top: top as i32,
            right: right as i32,
            bottom: bottom as i32,
        }
    }
}

pub(crate) struct TextBuffer {
    buffer: glyphon::Buffer,
    attrs: TextAttrs,
}

pub(crate) struct TextState {
    pub(crate) font_system: FontSystem,
    pub(crate) swash_cache: SwashCache,
    pub(crate) viewport: Viewport,
    pub(crate) atlas: TextAtlas,
    pub(crate) text_renderer: TextRenderer,
    pub(crate) text_buffers: Vec<TextBuffer>,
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

    pub(crate) fn add_text(&mut self, text: &str, attrs: TextAttrs) {
        let mut buffer = glyphon::Buffer::new(
            &mut self.font_system,
            Metrics::new(attrs.font_size, attrs.line_height),
        );
        buffer.set_size(Some(attrs.width), Some(attrs.height));

        buffer.set_text(
            text,
            &Attrs::new().family(glyphon::Family::SansSerif),
            glyphon::Shaping::Advanced,
            None,
        );
        buffer.shape_until_scroll(&mut self.font_system, false);
        self.text_buffers.push(TextBuffer { buffer, attrs });
    }

    pub(crate) fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        resolution: Resolution,
        scroll_y: f32,
    ) {
        self.viewport.update(queue, resolution);
        for TextBuffer { buffer, attrs } in &self.text_buffers {
            let bounds = attrs.bounds(scroll_y);
            self.text_renderer
                .prepare(
                    device,
                    queue,
                    &mut self.font_system,
                    &mut self.atlas,
                    &self.viewport,
                    [TextArea {
                        buffer,
                        left: attrs.x,
                        top: attrs.y - scroll_y,
                        scale: 1.0,
                        bounds,
                        default_color: attrs.color,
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
