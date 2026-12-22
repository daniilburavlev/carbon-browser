use dom::text::{FontFace, FontMetrics, LineMetrics};
use glyphon::{
    Attrs, Cache, Color, Family, FontSystem, Metrics, Resolution, Style, SwashCache, TextArea,
    TextAtlas, TextRenderer, Viewport, Weight,
};
use std::sync::{Arc, Mutex};
use wgpu::MultisampleState;

#[derive(Clone, Copy, Debug)]
pub struct TextAttrs {
    pub x: f32,
    /// Baseline of the fragment, in layout (logical) pixels.
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub font_size: f32,
    pub line_height: f32,
    pub face: FontFace,
    pub color: Color,
}

fn glyph_attrs(face: FontFace) -> Attrs<'static> {
    let (family, weight, style) = match face {
        FontFace::Monospace => (Family::Monospace, Weight::NORMAL, Style::Normal),
        FontFace::Regular => (Family::SansSerif, Weight::NORMAL, Style::Normal),
        FontFace::Bold => (Family::SansSerif, Weight::BOLD, Style::Normal),
        FontFace::Italic => (Family::SansSerif, Weight::NORMAL, Style::Italic),
        FontFace::BoldItalic => (Family::SansSerif, Weight::BOLD, Style::Italic),
    };
    Attrs::new().family(family).weight(weight).style(style)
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
    /// Distance from the top of the buffer to the first line's baseline, in
    /// buffer units. Used to anchor the fragment's baseline exactly.
    ascent: f32,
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
        // Fragments are already wrapped by the layout engine, so the buffer is
        // unbounded to prevent glyphon from re-wrapping them here.
        buffer.set_size(None, None);

        buffer.set_text(
            text,
            &glyph_attrs(attrs.face),
            glyphon::Shaping::Advanced,
            None,
        );
        buffer.shape_until_scroll(&mut self.font_system, false);
        let ascent = buffer
            .layout_runs()
            .next()
            .map(|run| run.line_y)
            .unwrap_or(attrs.line_height * 0.8);
        self.text_buffers.push(TextBuffer {
            buffer,
            attrs,
            ascent,
        });
    }

    pub(crate) fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        resolution: Resolution,
        scroll_y: f32,
    ) {
        self.viewport.update(queue, resolution);
        let scale = self.scale;
        let text_areas: Vec<TextArea> = self
            .text_buffers
            .iter()
            .map(
                |TextBuffer {
                     buffer,
                     attrs,
                     ascent,
                 }| {
                    // Layout produces logical (scale independent) coordinates, the
                    // rect pipeline multiplies them by `scale` in the shader, so the
                    // text areas are converted to physical pixels the same way.
                    let left = attrs.x * scale;
                    let baseline = (attrs.y - scroll_y) * scale;
                    TextArea {
                        buffer,
                        left,
                        top: baseline - ascent * scale,
                        scale,
                        bounds: glyphon::TextBounds {
                            left: (left - 1.0).floor() as i32,
                            top: (baseline - ascent * scale - 1.0).floor() as i32,
                            right: (left + attrs.width * scale + 1.0).ceil() as i32,
                            bottom: (baseline + (attrs.line_height - ascent) * scale + 1.0).ceil()
                                as i32,
                        },
                        default_color: attrs.color,
                        custom_glyphs: &[],
                    }
                },
            )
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
}

impl FontMetricsProvider {
    pub fn new() -> Self {
        Self {
            font_system: Arc::new(Mutex::new(FontSystem::new())),
        }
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
        buffer.set_text(text, &glyph_attrs(face), glyphon::Shaping::Advanced, None);
        buffer.shape_until_scroll(&mut font_system, false);
        buffer
    }
}

impl Default for FontMetricsProvider {
    fn default() -> Self {
        Self::new()
    }
}

const LINE_HEIGHT_MULTIPLIER: f32 = 1.2;

impl FontMetrics for FontMetricsProvider {
    fn measure(&self, text: &str, size: f32, face: FontFace) -> f32 {
        let line_height = size * LINE_HEIGHT_MULTIPLIER;
        let buffer = self.make_buffer(text, size, line_height, face);
        buffer
            .layout_runs()
            .fold(0.0_f32, |width, run| run.line_w.max(width))
    }

    fn line_metrics(&self, size: f32, _face: FontFace) -> LineMetrics {
        LineMetrics {
            ascent: size * 0.8,
            descent: size * 0.2,
            line_height: size * LINE_HEIGHT_MULTIPLIER,
        }
    }
}
