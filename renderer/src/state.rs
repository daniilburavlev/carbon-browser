use crate::camera::Globals;
use crate::pipeline::create_rect_pipeline;
use crate::rect::{QUAD_INDICES, Rect};
use std::sync::Arc;
use wgpu::util::{DeviceExt, RenderEncoder};
use winit::{keyboard::KeyCode, window::Window};

pub(crate) const LINE_HEIGHT: f32 = 40.0;

pub(crate) struct State {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    is_surface_configured: bool,
    window: Arc<Window>,
    render_pipeline: wgpu::RenderPipeline,
    camera_buffer: wgpu::Buffer,
    camera_bind_group: wgpu::BindGroup,
    quad_index_buffer: wgpu::Buffer,
    rect_buffer: wgpu::Buffer,
    rect_capacity: u32,
    num_rects: u32,
    scale: f32,
    content_height: f32,
    scroll_y: f32,
}

impl State {
    pub async fn new(window: Arc<Window>) -> anyhow::Result<Self> {
        let size = window.inner_size();

        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::PRIMARY,
            flags: Default::default(),
            memory_budget_thresholds: Default::default(),
            backend_options: Default::default(),
            display: None,
        });

        let surface = instance.create_surface(window.clone()).unwrap();

        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::default(),
                compatible_surface: Some(&surface),
                force_fallback_adapter: false,
                apply_limit_buckets: true,
            })
            .await?;

        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: None,
                required_features: wgpu::Features::empty(),
                experimental_features: wgpu::ExperimentalFeatures::disabled(),
                required_limits: wgpu::Limits::default(),
                memory_hints: Default::default(),
                trace: wgpu::Trace::Off,
            })
            .await?;

        let surface_caps = surface.get_capabilities(&adapter);

        let surface_format = surface_caps
            .formats
            .iter()
            .find(|f| f.is_srgb())
            .copied()
            .unwrap_or(surface_caps.formats[0]);

        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: surface_format,
            width: size.width,
            height: size.height,
            present_mode: surface_caps.present_modes[0],
            alpha_mode: surface_caps.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
            color_space: wgpu::SurfaceColorSpace::Auto,
        };

        let (camera_layout, render_pipeline) = create_rect_pipeline(&device, surface_format);

        let scale = 1.0_f32;
        let globals = Globals::new(size.width as f32, size.height as f32, scale, [0.0, 0.0]);
        let camera_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("camera_buffer"),
            contents: bytemuck::bytes_of(&globals),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let camera_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("camera_bind"),
            layout: &camera_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: camera_buffer.as_entire_binding(),
            }],
        });

        let quad_index_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("quad_indices"),
            contents: bytemuck::cast_slice(QUAD_INDICES),
            usage: wgpu::BufferUsages::INDEX,
        });

        let (rects, content_height) = Self::demo_content();
        let rect_capacity = rects.len() as u32;
        let rect_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("rect_instances"),
            contents: bytemuck::cast_slice(&rects),
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        });

        Ok(Self {
            surface,
            device,
            queue,
            config,
            is_surface_configured: false,
            window,
            render_pipeline,
            camera_buffer,
            camera_bind_group,
            quad_index_buffer,
            rect_buffer,
            rect_capacity,
            num_rects: rects.len() as u32,
            scale,
            content_height,
            scroll_y: 0.0,
        })
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        if width > 0 && height > 0 {
            self.config.width = width;
            self.config.height = height;
            self.surface.configure(&self.device, &self.config);
            self.is_surface_configured = true;
            self.clamp_scroll();
        }
    }

    pub fn set_rects(&mut self, rects: &[Rect], content_height: f32) {
        self.content_height = content_height;
        self.num_rects = rects.len() as u32;
        let bytes = bytemuck::cast_slice(rects);
        if self.num_rects <= self.rect_capacity {
            self.queue.write_buffer(&self.rect_buffer, 0, bytes);
        } else {
            self.rect_buffer.destroy();
            self.rect_buffer = self
                .device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("rect_instances"),
                    contents: bytes,
                    usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                });
            self.rect_capacity = self.num_rects;
        }
        self.clamp_scroll();
    }

    pub fn scroll(&mut self, delta_y: f32) {
        self.scroll_y -= delta_y;
        self.clamp_scroll();
    }

    fn clamp_scroll(&mut self) {
        let viewport = self.config.height as f32 / self.scale;
        let max_scroll = (self.content_height - viewport).max(0.0);
        self.scroll_y = self.scroll_y.clamp(0.0, max_scroll);
    }

    pub fn render(&mut self) -> anyhow::Result<()> {
        self.window.request_redraw();

        if !self.is_surface_configured {
            return Ok(());
        }

        let globals = Globals::new(
            self.config.width as f32,
            self.config.height as f32,
            self.scale,
            [0.0, self.scroll_y],
        );
        self.queue
            .write_buffer(&self.camera_buffer, 0, bytemuck::bytes_of(&globals));

        let output = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(surface_texture) => surface_texture,
            wgpu::CurrentSurfaceTexture::Suboptimal(surface_texture) => surface_texture,
            wgpu::CurrentSurfaceTexture::Timeout
            | wgpu::CurrentSurfaceTexture::Occluded
            | wgpu::CurrentSurfaceTexture::Validation => {
                return Ok(());
            }
            wgpu::CurrentSurfaceTexture::Outdated => {
                self.surface.configure(&self.device, &self.config);
                return Ok(());
            }
            wgpu::CurrentSurfaceTexture::Lost => {
                anyhow::bail!("Lost device");
            }
        };

        let view = output
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("Render Encoder"),
            });

        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("ui_rects"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });

            pass.set_pipeline(&self.render_pipeline);
            pass.set_bind_group(0, Some(&self.camera_bind_group), &[]);
            pass.set_vertex_buffer(0, self.rect_buffer.slice(..));
            pass.set_index_buffer(self.quad_index_buffer.slice(..), wgpu::IndexFormat::Uint16);
            pass.draw_indexed(0..6, 0, 0..self.num_rects);
        }

        self.queue.submit(std::iter::once(encoder.finish()));
        self.queue.present(output);

        Ok(())
    }

    pub fn handle_key(
        &mut self,
        _event_loop: &winit::event_loop::ActiveEventLoop,
        code: KeyCode,
        is_pressed: bool,
    ) {
        if !is_pressed {
            return;
        }
        let viewport = self.content_height as f32 / self.scale;
        match code {
            KeyCode::ArrowDown => self.scroll(-LINE_HEIGHT),
            KeyCode::ArrowUp => self.scroll(LINE_HEIGHT),
            _ => {}
        }
    }

    pub fn update(&mut self) {}

    fn demo_content() -> (Vec<Rect>, f32) {
        let palette: [[f32; 4]; 3] = [
            [0.90, 0.30, 0.30, 1.0],
            [0.30, 0.90, 0.30, 1.0],
            [0.30, 0.30, 0.90, 1.0],
        ];
        let rects = (0..10)
            .map(|i| Rect::new([20.0, i as f32 * 60.0], [300.0, 40.0], palette[i % 3]))
            .collect();
        (rects, 3000.0)
    }
}
