use dom::text::{FontFace, FontMetrics, LineMetrics};
use glyphon::{
    Attrs, Cache, Color, FontSystem, Metrics, Resolution, SwashCache, TextArea, TextAtlas,
    TextRenderer, Viewport,
};
use std::sync::{Arc, Mutex};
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

    fn width_with_scale(&self, scale: f32) -> f32 {
        self.width * scale
    }

    fn height_with_scale(&self, scale: f32) -> f32 {
        self.height * scale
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
    pub(crate) scale: f32,
}

impl TextState {
    pub(crate) fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        surface_format: wgpu::TextureFormat,
        scale: f32,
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
            scale,
        }
    }

    pub(crate) fn add_text(&mut self, text: &str, attrs: TextAttrs) {
        let mut buffer = glyphon::Buffer::new(
            &mut self.font_system,
            Metrics::new(attrs.font_size, attrs.line_height),
        );
        buffer.set_size(
            Some(attrs.width_with_scale(self.scale)),
            Some(attrs.height_with_scale(self.scale)),
        );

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
        let text_areas: Vec<TextArea> = self
            .text_buffers
            .iter()
            .map(|TextBuffer { buffer, attrs }| TextArea {
                buffer,
                left: attrs.x,
                top: attrs.y - scroll_y,
                scale: self.scale,
                bounds: attrs.bounds(scroll_y),
                default_color: attrs.color,
                custom_glyphs: &[],
            })
            .collect();
        self.text_renderer
            .prepare(
                device,
                queue,
                &mut self.font_system,
                &mut self.atlas,
                &self.viewport,
                text_areas,
                &mut self.swash_cache,
            )
            .unwrap();
    }

    pub(crate) fn render(&mut self, pass: &mut wgpu::RenderPass<'_>) {
        match self.text_renderer.render(&self.atlas, &self.viewport, pass) {
            Ok(_) => tracing::info!("text rendered"),
            Err(e) => tracing::error!("text render failed: {e}"),
        }
    }
}

#[derive(Clone, Debug)]
pub struct FontMetricsProvider {
    font_system: Arc<Mutex<FontSystem>>,
    scale: f32,
}

impl FontMetricsProvider {
    pub fn new(scale: f32) -> Self {
        Self {
            font_system: Arc::new(Mutex::new(FontSystem::new())),
            scale,
        }
    }

    fn attrs(face: FontFace) -> Attrs<'static> {
        Attrs::new()
    }

    fn make_buffer(
        &self,
        text: &str,
        size: f32,
        line_height: f32,
        face: FontFace,
    ) -> glyphon::Buffer {
        let mut font_system = self.font_system.lock().unwrap();
        let metrics = Metrics::new(size, line_height);
        let mut buffer = glyphon::Buffer::new(&mut font_system, metrics);
        buffer.set_size(Some(f32::MAX), Some(f32::MAX));
        buffer.set_text(text, &Self::attrs(face), glyphon::Shaping::Advanced, None);
        buffer.shape_until_scroll(&mut font_system, false);
        buffer
    }
}

const LINE_HEIGHT_MULTIPLIER: f32 = 1.2;

impl FontMetrics for FontMetricsProvider {
    fn measure(&self, text: &str, size: f32, face: FontFace) -> f32 {
        let size = size * self.scale;
        let line_height = size * LINE_HEIGHT_MULTIPLIER;
        let buffer = self.make_buffer(text, size, line_height, face);
        buffer
            .layout_runs()
            .fold(0.0_f32, |width, run| run.line_w.max(width))
    }

    fn line_metrics(&self, size: f32, face: FontFace) -> LineMetrics {
        let size = size * self.scale;
        let sample = "Ag";
        let line_height = size * LINE_HEIGHT_MULTIPLIER;
        let buffer = self.make_buffer(sample, size, line_height, face);
        let line = buffer
            .layout_runs()
            .next()
            .expect("sample string produced no layout line");
        let ascent = size * 0.8;
        let descent = size * 0.2;
        LineMetrics {
            ascent,
            descent,
            line_height,
        }
    }
}
