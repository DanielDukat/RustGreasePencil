// SPDX-FileCopyrightText: 2023-2026 Blender Authors
// SPDX-FileCopyrightText: 2026 RustGreasePencil Contributors
//
// SPDX-License-Identifier: GPL-2.0-or-later

//! Hardware-accelerated `wgpu` Grease Pencil v3 Renderer for the native desktop viewport.

use bytemuck::{Pod, Zeroable};
use gp_core::LayerBlendMode;
use wgpu::util::DeviceExt;

use crate::camera::ViewportCamera;
use crate::geometry::{DrawBatch, FillVertex, GridVertex, RenderSceneData, StrokeSegmentInstance};

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct CameraUniform {
    view_proj: [[f32; 4]; 4],
    viewport_and_proj: [f32; 4],
}

/// GPU pipeline & dynamic buffers for rendering Grease Pencil scenes inside a `wgpu::RenderPass`.
pub struct GpWgpuRenderer {
    camera_buffer: wgpu::Buffer,
    camera_bind_group: wgpu::BindGroup,
    grid_pipeline: wgpu::RenderPipeline,
    fill_pipeline: wgpu::RenderPipeline,
    fill_pipeline_add: wgpu::RenderPipeline,
    fill_pipeline_mul: wgpu::RenderPipeline,
    stroke_pipeline: wgpu::RenderPipeline,
    stroke_pipeline_add: wgpu::RenderPipeline,
    stroke_pipeline_mul: wgpu::RenderPipeline,

    grid_buffer: Option<wgpu::Buffer>,
    grid_count: u32,
    fill_buffer: Option<wgpu::Buffer>,
    stroke_buffer: Option<wgpu::Buffer>,
    batches: Vec<DrawBatch>,
}

impl GpWgpuRenderer {
    pub fn new(device: &wgpu::Device, target_format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("gp_shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shader.wgsl").into()),
        });

        let camera_uniform = CameraUniform {
            view_proj: glam::Mat4::IDENTITY.to_cols_array_2d(),
            viewport_and_proj: [800.0, 600.0, 1.0, 0.0],
        };

        let camera_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("gp_camera_uniform"),
            contents: bytemuck::bytes_of(&camera_uniform),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("gp_camera_bgl"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });

        let camera_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("gp_camera_bg"),
            layout: &bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: camera_buffer.as_entire_binding(),
            }],
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("gp_pipeline_layout"),
            bind_group_layouts: &[&bind_group_layout],
            push_constant_ranges: &[],
        });

        let alpha_blend = Some(wgpu::BlendState::ALPHA_BLENDING);
        let add_blend = Some(wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::SrcAlpha,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent::OVER,
        });
        let mul_blend = Some(wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::Dst,
                dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent::OVER,
        });

        let basic_vbl = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<GridVertex>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &[
                wgpu::VertexAttribute {
                    offset: 0,
                    shader_location: 0,
                    format: wgpu::VertexFormat::Float32x3,
                },
                wgpu::VertexAttribute {
                    offset: 12,
                    shader_location: 1,
                    format: wgpu::VertexFormat::Float32x4,
                },
            ],
        };

        let grid_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("gp_grid_pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_basic"),
                buffers: &[basic_vbl.clone()],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_basic"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: target_format,
                    blend: alpha_blend,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::LineList,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        let make_fill = |label: &str, blend: Option<wgpu::BlendState>| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_basic"),
                    buffers: &[basic_vbl.clone()],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("fs_basic"),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: target_format,
                        blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    cull_mode: None,
                    ..Default::default()
                },
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview: None,
                cache: None,
            })
        };
        let fill_pipeline = make_fill("gp_fill_pipeline", alpha_blend);
        let fill_pipeline_add = make_fill("gp_fill_pipeline_add", add_blend);
        let fill_pipeline_mul = make_fill("gp_fill_pipeline_mul", mul_blend);

        let stroke_ibl = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<StrokeSegmentInstance>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &[
                wgpu::VertexAttribute {
                    offset: 0,
                    shader_location: 0,
                    format: wgpu::VertexFormat::Float32x4,
                },
                wgpu::VertexAttribute {
                    offset: 16,
                    shader_location: 1,
                    format: wgpu::VertexFormat::Float32x4,
                },
                wgpu::VertexAttribute {
                    offset: 32,
                    shader_location: 2,
                    format: wgpu::VertexFormat::Float32x4,
                },
                wgpu::VertexAttribute {
                    offset: 48,
                    shader_location: 3,
                    format: wgpu::VertexFormat::Float32x4,
                },
                wgpu::VertexAttribute {
                    offset: 64,
                    shader_location: 4,
                    format: wgpu::VertexFormat::Float32x4,
                },
            ],
        };

        let make_stroke = |label: &str, blend: Option<wgpu::BlendState>| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_stroke"),
                    buffers: &[stroke_ibl.clone()],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("fs_stroke"),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: target_format,
                        blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    cull_mode: None,
                    ..Default::default()
                },
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview: None,
                cache: None,
            })
        };
        let stroke_pipeline = make_stroke("gp_stroke_pipeline", alpha_blend);
        let stroke_pipeline_add = make_stroke("gp_stroke_pipeline_add", add_blend);
        let stroke_pipeline_mul = make_stroke("gp_stroke_pipeline_mul", mul_blend);

        Self {
            camera_buffer,
            camera_bind_group,
            grid_pipeline,
            fill_pipeline,
            fill_pipeline_add,
            fill_pipeline_mul,
            stroke_pipeline,
            stroke_pipeline_add,
            stroke_pipeline_mul,
            grid_buffer: None,
            grid_count: 0,
            fill_buffer: None,
            stroke_buffer: None,
            batches: Vec::new(),
        }
    }

    /// Upload camera uniform and current frame's scene geometry to the GPU.
    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        camera: &ViewportCamera,
        width: f32,
        height: f32,
        scene: &RenderSceneData,
    ) {
        let aspect = width / height.max(1.0);
        let proj = camera.proj_matrix(aspect);
        let vp = proj * camera.view_matrix();
        let uniform = CameraUniform {
            view_proj: vp.to_cols_array_2d(),
            viewport_and_proj: [width.max(1.0), height.max(1.0), proj.y_axis.y, 0.0],
        };
        queue.write_buffer(&self.camera_buffer, 0, bytemuck::bytes_of(&uniform));

        self.grid_count = scene.grid_lines.len() as u32;
        self.grid_buffer = if !scene.grid_lines.is_empty() {
            Some(device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("gp_grid_vb"),
                contents: bytemuck::cast_slice(&scene.grid_lines),
                usage: wgpu::BufferUsages::VERTEX,
            }))
        } else {
            None
        };

        self.fill_buffer = if !scene.fill_vertices.is_empty() {
            Some(device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("gp_fill_vb"),
                contents: bytemuck::cast_slice::<FillVertex, u8>(&scene.fill_vertices),
                usage: wgpu::BufferUsages::VERTEX,
            }))
        } else {
            None
        };

        self.stroke_buffer = if !scene.stroke_segments.is_empty() {
            Some(device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("gp_stroke_ib"),
                contents: bytemuck::cast_slice(&scene.stroke_segments),
                usage: wgpu::BufferUsages::VERTEX,
            }))
        } else {
            None
        };
        self.batches = scene.batches.clone();
    }

    /// Issue draw calls inside the active `wgpu::RenderPass` in exact per-stroke painter's order.
    pub fn paint(&self, pass: &mut wgpu::RenderPass<'_>) {
        if let (Some(buf), count) = (&self.grid_buffer, self.grid_count) {
            if count > 0 {
                pass.set_pipeline(&self.grid_pipeline);
                pass.set_bind_group(0, &self.camera_bind_group, &[]);
                pass.set_vertex_buffer(0, buf.slice(..));
                pass.draw(0..count, 0..1);
            }
        }

        for batch in &self.batches {
            if batch.fill_count > 0 {
                if let Some(buf) = &self.fill_buffer {
                    let pipe = match batch.blend_mode {
                        LayerBlendMode::Add => &self.fill_pipeline_add,
                        LayerBlendMode::Multiply => &self.fill_pipeline_mul,
                        _ => &self.fill_pipeline,
                    };
                    pass.set_pipeline(pipe);
                    pass.set_bind_group(0, &self.camera_bind_group, &[]);
                    pass.set_vertex_buffer(0, buf.slice(..));
                    pass.draw(batch.fill_start..(batch.fill_start + batch.fill_count), 0..1);
                }
            }
            if batch.stroke_count > 0 {
                if let Some(buf) = &self.stroke_buffer {
                    let pipe = match batch.blend_mode {
                        LayerBlendMode::Add => &self.stroke_pipeline_add,
                        LayerBlendMode::Multiply => &self.stroke_pipeline_mul,
                        _ => &self.stroke_pipeline,
                    };
                    pass.set_pipeline(pipe);
                    pass.set_bind_group(0, &self.camera_bind_group, &[]);
                    pass.set_vertex_buffer(0, buf.slice(..));
                    pass.draw(
                        0..6,
                        batch.stroke_start..(batch.stroke_start + batch.stroke_count),
                    );
                }
            }
        }
    }
}
