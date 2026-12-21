use std::sync::Arc;

use anyhow::{Context, Result};
use image::RgbaImage;
use wgpu::util::DeviceExt;
use winit::{dpi::PhysicalSize, window::Window};

use crate::canvas::{HEIGHT, Vertex, WIDTH};

/// Drawing and hit testing must use the same letterboxed viewport.
#[derive(Clone, Copy, Debug)]
pub struct Viewport {
    x: f32,
    y: f32,
    scale: f32,
}

impl Viewport {
    pub fn fit(w: u32, h: u32) -> Self {
        let (w, h) = (w as f32, h as f32);
        let scale = (w / WIDTH).min(h / HEIGHT);
        Self {
            x: (w - WIDTH * scale) * 0.5,
            y: (h - HEIGHT * scale) * 0.5,
            scale,
        }
    }

    pub fn logical(&self, x: f32, y: f32) -> Option<[f32; 2]> {
        let x = (x - self.x) / self.scale;
        let y = (y - self.y) / self.scale;
        ((0.0..WIDTH).contains(&x) && (0.0..HEIGHT).contains(&y)).then_some([x, y])
    }
}

pub struct Renderer {
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::RenderPipeline,
    atlas: wgpu::BindGroup,
    buffer: wgpu::Buffer,
    pub viewport: Viewport,
}

impl Renderer {
    pub async fn new(window: Arc<Window>, image: &RgbaImage) -> Result<Self> {
        let size = window.inner_size();
        let instance = wgpu::Instance::default();
        let surface = instance.create_surface(window)?;
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                compatible_surface: Some(&surface),
                ..Default::default()
            })
            .await
            .context("没有找到兼容的图形设备")?;
        let info = adapter.get_info();
        eprintln!("Robin | {} ({:?})", info.name, info.backend);
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor::default())
            .await?;
        let mut config = surface
            .get_default_config(&adapter, size.width.max(1), size.height.max(1))
            .context("无法配置窗口交换链")?;
        config.format = surface
            .get_capabilities(&adapter)
            .formats
            .into_iter()
            .find(wgpu::TextureFormat::is_srgb)
            .context("需要 sRGB 表面格式")?;
        surface.configure(&device, &config);

        let shader = device.create_shader_module(wgpu::include_wgsl!("sprite.wgsl"));
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Robin 2D"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: size_of::<Vertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Unorm8x4],
                }],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: config.format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview: None,
            cache: None,
        });

        let texture = device.create_texture_with_data(
            &queue,
            &wgpu::TextureDescriptor {
                label: Some("Robin atlas"),
                size: wgpu::Extent3d {
                    width: image.width(),
                    height: image.height(),
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8UnormSrgb,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            image.as_raw(),
        );
        let view = texture.create_view(&Default::default());
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let atlas = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Robin sprites"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });
        let buffer = vertex_buffer(&device, 32 * 1024);
        Ok(Self {
            surface,
            config,
            device,
            queue,
            pipeline,
            atlas,
            buffer,
            viewport: Viewport::fit(size.width, size.height),
        })
    }

    pub fn resize(&mut self, size: PhysicalSize<u32>) {
        self.viewport = Viewport::fit(size.width, size.height);
        if self.viewport.scale > 0. {
            self.config.width = size.width;
            self.config.height = size.height;
            self.surface.configure(&self.device, &self.config);
        }
    }

    pub fn draw(&mut self, vertices: &[Vertex]) -> Result<(), wgpu::SurfaceError> {
        let vp = self.viewport;
        if vp.scale == 0. {
            return Ok(());
        }
        let frame = self.surface.get_current_texture()?;
        let view = frame.texture.create_view(&Default::default());
        let bytes = bytemuck::cast_slice(vertices);
        if bytes.len() as u64 > self.buffer.size() {
            self.buffer = vertex_buffer(&self.device, bytes.len().next_power_of_two() as u64);
        }
        self.queue.write_buffer(&self.buffer, 0, bytes);

        let mut encoder = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Robin scene"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_viewport(vp.x, vp.y, WIDTH * vp.scale, HEIGHT * vp.scale, 0., 1.);
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.atlas, &[]);
            pass.set_vertex_buffer(0, self.buffer.slice(..));
            pass.draw(0..vertices.len() as u32, 0..1);
        }
        self.queue.submit([encoder.finish()]);
        frame.present();
        Ok(())
    }
}

fn vertex_buffer(device: &wgpu::Device, size: u64) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("Robin vertices"),
        size,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn input_ignores_bars_and_maps_to_the_same_logical_center() {
        for (w, h) in [(1280, 720), (1920, 1080), (2560, 1080), (1024, 768)] {
            assert_eq!(
                Viewport::fit(w, h).logical(w as f32 * 0.5, h as f32 * 0.5),
                Some([640., 360.])
            );
        }
        assert!(Viewport::fit(2560, 1080).logical(50., 320.).is_none());
        assert!(Viewport::fit(1024, 768).logical(200., 50.).is_none());
        assert!(Viewport::fit(0, 0).logical(0., 0.).is_none());
    }
}
