use bytemuck::{Pod, Zeroable};
use iced::{Rectangle, wgpu::*, widget::shader};

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Vertex {
    pub pos: [f32; 2],
    pub uv: [f32; 2],
    pub color: [f32; 3],
    pub params: [f32; 4],
}
#[derive(Debug, Default)]
pub struct Mesh(pub Vec<Vertex>);
pub struct Pipeline {
    pipeline: RenderPipeline,
    vertices: Option<Buffer>,
}

impl shader::Pipeline for Pipeline {
    fn new(device: &Device, _: &Queue, format: TextureFormat) -> Self {
        let module = device.create_shader_module(include_wgsl!("scene.wgsl"));
        let pipeline=device.create_render_pipeline(&RenderPipelineDescriptor{
            label:Some("KaleiDiskScope geometry"),layout:None,
            vertex:VertexState{module:&module,entry_point:Some("vs"),compilation_options:Default::default(),
                buffers:&[VertexBufferLayout{array_stride:size_of::<Vertex>() as u64,step_mode:VertexStepMode::Vertex,
                    attributes:&vertex_attr_array![0=>Float32x2,1=>Float32x2,2=>Float32x3,3=>Float32x4]}]},
            fragment:Some(FragmentState{module:&module,entry_point:Some("fs"),compilation_options:Default::default(),
                targets:&[Some(ColorTargetState{format,blend:None,write_mask:ColorWrites::ALL})]}),
            primitive:Default::default(), depth_stencil:None,multisample:Default::default(),multiview:None,cache:None,
        });
        Self {
            pipeline,
            vertices: None,
        }
    }
}

impl shader::Primitive for Mesh {
    type Pipeline = Pipeline;
    fn prepare(
        &self,
        p: &mut Pipeline,
        device: &Device,
        queue: &Queue,
        _: &Rectangle,
        _: &shader::Viewport,
    ) {
        let bytes = bytemuck::cast_slice(&self.0);
        let size = bytes.len() as u64;
        if p.vertices.as_ref().is_none_or(|v| v.size() < size) {
            p.vertices = Some(device.create_buffer(&BufferDescriptor {
                label: Some("disk vertices"),
                size: size.next_power_of_two().max(4),
                usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
        }
        queue.write_buffer(p.vertices.as_ref().unwrap(), 0, bytes);
    }
    fn draw(&self, p: &Pipeline, pass: &mut RenderPass<'_>) -> bool {
        pass.set_pipeline(&p.pipeline);
        pass.set_vertex_buffer(0, p.vertices.as_ref().unwrap().slice(..));
        pass.draw(0..self.0.len() as u32, 0..1);
        true
    }
}
