use iced::{Rectangle, wgpu::*, widget::shader};
use kalei_core::Vertex;

#[derive(Debug, Default)]
pub struct Mesh(pub Vec<Vertex>);
pub struct Pipeline {
    pipeline: RenderPipeline,
    vertices: Option<Buffer>,
}

impl shader::Pipeline for Pipeline {
    fn new(device: &Device, _: &Queue, format: TextureFormat) -> Self {
        let pipeline = kalei_core::render_pipeline(device, format);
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
