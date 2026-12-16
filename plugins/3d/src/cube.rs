//! Ported from gfx-rs/wgpu examples/features/src/shadow/mod.rs and examples/features/src/cube/mod.rs
//! @ 10239959d28d4283d89fd2fb0b04475881ba3f4f (v30.0.0). Copyright (c) 2025 The gfx-rs developers.
//! MIT OR Apache-2.0, used under Apache-2.0; see NOTICE and third_party/wgpu/PORTED.md.
//!
//! Modified for parallax-3d: shadow's cube (positions and normals), its two lights, Lambert shading and depth buffer,
//! drawn with cube's camera and clear colour; no plane, no shadow pass, one entity. The cube turns by animation time
//! (shadow turns it a fixed angle per frame), about two axes so every face comes round. Behind the [`Renderer`] trait
//! instead of the examples' framework.

use std::f32::consts;

use bytemuck::{Pod, Zeroable};
use wgpu::util::DeviceExt;

use crate::{FrameTime, Next, Renderer, SurfaceSize};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Vertex {
    _pos: [i8; 4],
    _normal: [i8; 4],
}

fn vertex(pos: [i8; 3], nor: [i8; 3]) -> Vertex {
    Vertex {
        _pos: [pos[0], pos[1], pos[2], 1],
        _normal: [nor[0], nor[1], nor[2], 0],
    }
}

fn create_cube() -> (Vec<Vertex>, Vec<u16>) {
    let vertex_data = [
        // top (0, 0, 1)
        vertex([-1, -1, 1], [0, 0, 1]),
        vertex([1, -1, 1], [0, 0, 1]),
        vertex([1, 1, 1], [0, 0, 1]),
        vertex([-1, 1, 1], [0, 0, 1]),
        // bottom (0, 0, -1)
        vertex([-1, 1, -1], [0, 0, -1]),
        vertex([1, 1, -1], [0, 0, -1]),
        vertex([1, -1, -1], [0, 0, -1]),
        vertex([-1, -1, -1], [0, 0, -1]),
        // right (1, 0, 0)
        vertex([1, -1, -1], [1, 0, 0]),
        vertex([1, 1, -1], [1, 0, 0]),
        vertex([1, 1, 1], [1, 0, 0]),
        vertex([1, -1, 1], [1, 0, 0]),
        // left (-1, 0, 0)
        vertex([-1, -1, 1], [-1, 0, 0]),
        vertex([-1, 1, 1], [-1, 0, 0]),
        vertex([-1, 1, -1], [-1, 0, 0]),
        vertex([-1, -1, -1], [-1, 0, 0]),
        // front (0, 1, 0)
        vertex([1, 1, -1], [0, 1, 0]),
        vertex([-1, 1, -1], [0, 1, 0]),
        vertex([-1, 1, 1], [0, 1, 0]),
        vertex([1, 1, 1], [0, 1, 0]),
        // back (0, -1, 0)
        vertex([1, -1, 1], [0, -1, 0]),
        vertex([-1, -1, 1], [0, -1, 0]),
        vertex([-1, -1, -1], [0, -1, 0]),
        vertex([1, -1, -1], [0, -1, 0]),
    ];

    let index_data: &[u16] = &[
        0, 1, 2, 2, 3, 0, // top
        4, 5, 6, 6, 7, 4, // bottom
        8, 9, 10, 10, 11, 8, // right
        12, 13, 14, 14, 15, 12, // left
        16, 17, 18, 18, 19, 16, // front
        20, 21, 22, 22, 23, 20, // back
    ];

    (vertex_data.to_vec(), index_data.to_vec())
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct LightRaw {
    pos: [f32; 4],
    color: [f32; 4],
}

/// shadow's `GlobalUniforms`, `EntityUniforms` and lights, in one block (cube.wgsl's `Uniforms`).
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Uniforms {
    view_proj: [[f32; 4]; 4],
    world: [[f32; 4]; 4],
    color: [f32; 4],
    lights: [LightRaw; 2],
}

/// shadow's two lights: positions and colours.
const LIGHTS: [LightRaw; 2] = [
    LightRaw {
        pos: [7.0, -5.0, 10.0, 1.0],
        color: [0.5, 1.0, 0.5, 1.0],
    },
    LightRaw {
        pos: [-5.0, 7.0, 10.0, 1.0],
        color: [1.0, 0.5, 0.5, 1.0],
    },
];

/// Turns per second about the vertical axis and about the cube's own x axis.
const SPIN: [f32; 2] = [0.6, 0.35];

/// cube's clear colour.
pub const CLEAR: wgpu::Color = wgpu::Color {
    r: 0.1,
    g: 0.2,
    b: 0.3,
    a: 1.0,
};

/// A lit cube turning in front of the camera: the built-in renderer, and the example of the [`Renderer`] trait.
#[derive(Default)]
pub struct LitCube {
    state: Option<Ready>,
}

/// Everything made at `init`; the depth buffer and projection at `resize`.
struct Ready {
    device: wgpu::Device,
    queue: wgpu::Queue,
    vertex_buf: wgpu::Buffer,
    index_buf: wgpu::Buffer,
    index_count: usize,
    uniform_buf: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    pipeline: wgpu::RenderPipeline,
    depth: Option<wgpu::TextureView>,
    view_proj: glam::Mat4,
}

impl LitCube {
    const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

    // Kept as wgpu's example has it; glam 0.33.12 deprecated these two for its camera module.
    #[expect(deprecated, reason = "ported verbatim from wgpu's cube example")]
    fn generate_matrix(aspect_ratio: f32) -> glam::Mat4 {
        let projection = glam::Mat4::perspective_rh(consts::FRAC_PI_4, aspect_ratio, 1.0, 10.0);
        let view = glam::Mat4::look_at_rh(
            glam::Vec3::new(1.5f32, -5.0, 3.0),
            glam::Vec3::ZERO,
            glam::Vec3::Z,
        );
        projection * view
    }

    fn create_depth_texture(size: SurfaceSize, device: &wgpu::Device) -> wgpu::TextureView {
        let depth_texture = device.create_texture(&wgpu::TextureDescriptor {
            size: wgpu::Extent3d {
                width: size.width,
                height: size.height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: Self::DEPTH_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TRANSIENT_ATTACHMENT,
            label: None,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });

        depth_texture.create_view(&wgpu::TextureViewDescriptor::default())
    }
}

impl Renderer for LitCube {
    fn init(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, format: wgpu::TextureFormat) {
        let vertex_size = size_of::<Vertex>();
        let (vertex_data, index_data) = create_cube();
        let vertex_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Cubes Vertex Buffer"),
            contents: bytemuck::cast_slice(&vertex_data),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let index_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Cubes Index Buffer"),
            contents: bytemuck::cast_slice(&index_data),
            usage: wgpu::BufferUsages::INDEX,
        });
        let uniform_size = size_of::<Uniforms>() as wgpu::BufferAddress;
        let uniform_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Uniform Buffer"),
            size: uniform_size,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: wgpu::BufferSize::new(uniform_size),
                },
                count: None,
            }],
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            layout: &bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform_buf.as_entire_binding(),
            }],
            label: None,
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("main"),
            bind_group_layouts: &[Some(&bind_group_layout)],
            immediate_size: 0,
        });
        let shader = device.create_shader_module(wgpu::include_wgsl!("cube.wgsl"));
        let vertex_attr = wgpu::vertex_attr_array![0 => Sint8x4, 1 => Sint8x4];
        let vertex_buffers = [Some(wgpu::VertexBufferLayout {
            array_stride: vertex_size as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &vertex_attr,
        })];
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("main"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &vertex_buffers,
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(format.into())],
            }),
            primitive: wgpu::PrimitiveState {
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: Some(wgpu::Face::Back),
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: Self::DEPTH_FORMAT,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        self.state = Some(Ready {
            device: device.clone(),
            queue: queue.clone(),
            vertex_buf,
            index_buf,
            index_count: index_data.len(),
            uniform_buf,
            bind_group,
            pipeline,
            depth: None,
            view_proj: glam::Mat4::IDENTITY,
        });
    }

    fn resize(&mut self, size: SurfaceSize) {
        let Some(ready) = &mut self.state else {
            return;
        };
        ready.view_proj = Self::generate_matrix(size.width as f32 / size.height as f32);
        ready.depth = Some(Self::create_depth_texture(size, &ready.device));
    }

    fn render(&mut self, view: &wgpu::TextureView, time: FrameTime) -> Next {
        let Some(ready) = &self.state else {
            return Next::Frame;
        };
        let Some(depth) = &ready.depth else {
            return Next::Frame;
        };
        let turns = time.elapsed.as_secs_f32() * consts::TAU;
        let world = glam::Mat4::from_rotation_z(turns * SPIN[0])
            * glam::Mat4::from_rotation_x(turns * SPIN[1]);
        let uniforms = Uniforms {
            view_proj: ready.view_proj.to_cols_array_2d(),
            world: world.to_cols_array_2d(),
            color: [1.0, 1.0, 1.0, 1.0],
            lights: LIGHTS,
        };
        ready
            .queue
            .write_buffer(&ready.uniform_buf, 0, bytemuck::bytes_of(&uniforms));

        let mut encoder = ready
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(CLEAR),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: depth,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&ready.pipeline);
            pass.set_bind_group(0, &ready.bind_group, &[]);
            pass.set_index_buffer(ready.index_buf.slice(..), wgpu::IndexFormat::Uint16);
            pass.set_vertex_buffer(0, ready.vertex_buf.slice(..));
            pass.draw_indexed(0..ready.index_count as u32, 0, 0..1);
        }
        ready.queue.submit(Some(encoder.finish()));
        Next::Frame
    }
}
