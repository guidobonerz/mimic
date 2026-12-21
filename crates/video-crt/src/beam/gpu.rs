//! The beam stage on wgpu ([`super::SHADER`]): draws a [`BeamFrame`] into
//! a picture texture of the window's size, which the CRT shader then takes
//! as its source. Keeps the light of the frame and two excitation textures
//! (the last frame's, the next one's) in 16-bit floats.

use super::{params_bytes, BeamFrame, INSTANCE_FLOATS, PARAMS_SIZE};
use crate::overlay::Overlay;

const ENERGY: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
/// The finished picture's format.
pub const PICTURE: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// The textures of one target size.
struct Targets {
    size: (u32, u32),
    light: wgpu::TextureView,
    /// Excitation: `glow[current]` holds the last frame's end.
    glow: [wgpu::TextureView; 2],
    /// Carry bind groups reading `glow[i]`.
    carry: [wgpu::BindGroup; 2],
    current: usize,
    picture: wgpu::Texture,
    picture_view: wgpu::TextureView,
    _keep: Vec<wgpu::Texture>,
}

pub struct BeamRenderer {
    params: wgpu::Buffer,
    params_group: wgpu::BindGroup,
    carry_layout: wgpu::BindGroupLayout,
    resolve_layout: wgpu::BindGroupLayout,
    carry_pipeline: wgpu::RenderPipeline,
    line_pipeline: wgpu::RenderPipeline,
    resolve_pipeline: wgpu::RenderPipeline,
    sampler: wgpu::Sampler,
    instances: Option<(wgpu::Buffer, u64)>,
    /// The frame drawn last (its instances are in `instances`).
    frame: Option<BeamFrame>,
    /// A new frame waits to be drawn.
    pending: bool,
    targets: Option<Targets>,
    overlay: Option<wgpu::TextureView>,
    no_overlay: wgpu::TextureView,
}

fn texture_entry(binding: u32, filterable: bool) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

fn energy_targets(blend: Option<wgpu::BlendState>) -> [Option<wgpu::ColorTargetState>; 2] {
    let t = wgpu::ColorTargetState {
        format: ENERGY,
        blend,
        write_mask: wgpu::ColorWrites::ALL,
    };
    [Some(t.clone()), Some(t)]
}

impl BeamRenderer {
    pub fn new(device: &wgpu::Device) -> Self {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("beam"),
            source: wgpu::ShaderSource::Wgsl(super::SHADER.into()),
        });
        let params_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("beam params"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let carry_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("beam carry"),
            entries: &[texture_entry(0, false)],
        });
        let resolve_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("beam resolve"),
            entries: &[
                texture_entry(1, false),
                texture_entry(2, true),
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let params = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("beam params"),
            size: PARAMS_SIZE,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let params_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("beam params"),
            layout: &params_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: params.as_entire_binding(),
            }],
        });
        let layout = |groups: &[&wgpu::BindGroupLayout]| {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("beam"),
                bind_group_layouts: groups,
                push_constant_ranges: &[],
            })
        };
        let full = |label,
                    groups: &[&wgpu::BindGroupLayout],
                    fs,
                    targets: &[Option<wgpu::ColorTargetState>]| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&layout(groups)),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs_full"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(fs),
                    compilation_options: Default::default(),
                    targets,
                }),
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview: None,
                cache: None,
            })
        };
        let carry_pipeline = full(
            "beam carry",
            &[&params_layout, &carry_layout],
            "fs_carry",
            &energy_targets(None),
        );
        let resolve_pipeline = full(
            "beam resolve",
            &[&params_layout, &resolve_layout],
            "fs_resolve",
            &[Some(wgpu::ColorTargetState {
                format: PICTURE,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        );
        let add = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        };
        let line_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("beam lines"),
            layout: Some(&layout(&[&params_layout])),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_line"),
                compilation_options: Default::default(),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: (INSTANCE_FLOATS * 4) as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &wgpu::vertex_attr_array![
                        0 => Float32x4,
                        1 => Float32x4,
                        2 => Float32x4
                    ],
                }],
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_line"),
                compilation_options: Default::default(),
                targets: &energy_targets(Some(wgpu::BlendState {
                    color: add,
                    alpha: add,
                })),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("beam overlay"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let no_overlay = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("no overlay"),
                size: wgpu::Extent3d {
                    width: 1,
                    height: 1,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&Default::default());
        Self {
            params,
            params_group,
            carry_layout,
            resolve_layout,
            carry_pipeline,
            line_pipeline,
            resolve_pipeline,
            sampler,
            instances: None,
            frame: None,
            pending: false,
            targets: None,
            overlay: None,
            no_overlay,
        }
    }

    /// The overlay in front of the screen from now on (`None`: none).
    pub fn set_overlay(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        overlay: Option<&Overlay>,
    ) {
        self.overlay = overlay.map(|o| {
            let size = wgpu::Extent3d {
                width: o.width,
                height: o.height,
                depth_or_array_layers: 1,
            };
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("beam overlay"),
                size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &o.rgba,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(o.width * 4),
                    rows_per_image: Some(o.height),
                },
                size,
            );
            texture.create_view(&Default::default())
        });
    }

    /// Forget the glow: the next frame starts on a dark screen.
    pub fn clear(&mut self) {
        self.targets = None;
    }

    /// Hand over a new frame; drawn with the next [`Self::render`].
    pub fn submit(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, frame: BeamFrame) {
        let bytes: Vec<u8> = frame
            .instances
            .iter()
            .flat_map(|f| f.to_le_bytes())
            .collect();
        let need = (bytes.len() as u64).max(16);
        if self.instances.as_ref().is_none_or(|(_, cap)| *cap < need) {
            let cap = need.next_power_of_two();
            let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("beam segments"),
                size: cap,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            self.instances = Some((buffer, cap));
        }
        if let (Some((buffer, _)), false) = (&self.instances, bytes.is_empty()) {
            queue.write_buffer(buffer, 0, &bytes);
        }
        self.frame = Some(frame);
        self.pending = true;
    }

    fn ensure_targets(&mut self, device: &wgpu::Device, size: (u32, u32)) -> bool {
        if self.targets.as_ref().is_some_and(|t| t.size == size) {
            return false;
        }
        let make = |label, format, extra| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width: size.0,
                    height: size.1,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING
                    | extra,
                view_formats: &[],
            })
        };
        let light = make("beam light", ENERGY, wgpu::TextureUsages::empty());
        let g0 = make("beam glow", ENERGY, wgpu::TextureUsages::empty());
        let g1 = make("beam glow", ENERGY, wgpu::TextureUsages::empty());
        let picture = make("beam picture", PICTURE, wgpu::TextureUsages::COPY_SRC);
        let glow = [
            g0.create_view(&Default::default()),
            g1.create_view(&Default::default()),
        ];
        let carry = |view: &wgpu::TextureView| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("beam carry"),
                layout: &self.carry_layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(view),
                }],
            })
        };
        let carry = [carry(&glow[0]), carry(&glow[1])];
        self.targets = Some(Targets {
            size,
            light: light.create_view(&Default::default()),
            glow,
            carry,
            current: 0,
            picture_view: picture.create_view(&Default::default()),
            picture,
            _keep: vec![light, g0, g1],
        });
        true
    }

    /// Record the passes for a picture of `size` window pixels into
    /// `encoder` and return the picture (format [`PICTURE`]); `None`
    /// before the first frame. A new frame is drawn once; a new size
    /// draws the last frame again on a dark screen.
    pub fn render(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        size: (u32, u32),
    ) -> Option<&wgpu::Texture> {
        let size = (size.0.max(1), size.1.max(1));
        let fresh = self.ensure_targets(device, size);
        let frame = self.frame.as_ref()?;
        let draw = self.pending || fresh;
        let overlay = self.overlay.is_some();
        let mut bytes = params_bytes(frame, size, overlay);
        if fresh {
            // New textures start dark: nothing to carry.
            bytes[24..32].fill(0);
        }
        queue.write_buffer(&self.params, 0, &bytes);
        let targets = self.targets.as_mut()?;
        if draw {
            let next = 1 - targets.current;
            let attachments = |load: wgpu::LoadOp<wgpu::Color>| {
                [&targets.light, &targets.glow[next]].map(|view| {
                    Some(wgpu::RenderPassColorAttachment {
                        view,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load,
                            store: wgpu::StoreOp::Store,
                        },
                    })
                })
            };
            {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("beam carry"),
                    color_attachments: &attachments(wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT)),
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                });
                pass.set_pipeline(&self.carry_pipeline);
                pass.set_bind_group(0, &self.params_group, &[]);
                pass.set_bind_group(1, &targets.carry[targets.current], &[]);
                pass.draw(0..3, 0..1);
            }
            let count = frame.segments() as u32;
            if let (Some((buffer, _)), true) = (&self.instances, count > 0) {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("beam lines"),
                    color_attachments: &attachments(wgpu::LoadOp::Load),
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                });
                pass.set_pipeline(&self.line_pipeline);
                pass.set_bind_group(0, &self.params_group, &[]);
                pass.set_vertex_buffer(0, buffer.slice(..));
                pass.draw(0..6, 0..count);
            }
            targets.current = next;
            self.pending = false;
        }
        let resolve = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("beam resolve"),
            layout: &self.resolve_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&targets.light),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(
                        self.overlay.as_ref().unwrap_or(&self.no_overlay),
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
            ],
        });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("beam resolve"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &targets.picture_view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_pipeline(&self.resolve_pipeline);
            pass.set_bind_group(0, &self.params_group, &[]);
            pass.set_bind_group(1, &resolve, &[]);
            pass.draw(0..3, 0..1);
        }
        Some(&targets.picture)
    }
}
