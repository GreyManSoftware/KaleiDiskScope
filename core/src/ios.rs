// UIKit owns the CAMetalLayer and calls this bridge serially on the main thread.
use super::{Camera, Geometry, Mark, Mode, Scene, Type, render_pipeline};
use iced_core::{Point, Size};
use serde::Deserialize;
use std::{
    ffi::{CStr, CString, c_char, c_void},
    panic::{AssertUnwindSafe, catch_unwind},
    path::Path,
    ptr,
};
use wgpu::{util::DeviceExt, *};

struct Renderer {
    surface: Surface<'static>,
    device: Device,
    queue: Queue,
    config: SurfaceConfiguration,
    pipeline: RenderPipeline,
    last: Option<Geometry>,
}
#[derive(Deserialize)]
struct Item {
    name: String,
    size: u64,
    kind: usize,
    volume: usize,
}
#[derive(Deserialize)]
struct Frame {
    mode: usize,
    angle: f32,
    zoom: f32,
    selected: i32,
    drives: Vec<String>,
    items: Vec<Item>,
}

impl Renderer {
    async unsafe fn create(layer: *mut c_void) -> Option<Self> {
        let instance = Instance::new(&InstanceDescriptor {
            backends: Backends::METAL,
            ..Default::default()
        });
        let surface = unsafe {
            instance.create_surface_unsafe(SurfaceTargetUnsafe::CoreAnimationLayer(layer))
        }
        .ok()?;
        let adapter = instance
            .request_adapter(&RequestAdapterOptions {
                compatible_surface: Some(&surface),
                ..Default::default()
            })
            .await
            .ok()?;
        let (device, queue) = adapter
            .request_device(&DeviceDescriptor::default())
            .await
            .ok()?;
        let mut config = surface.get_default_config(&adapter, 0, 0)?;
        config.format = TextureFormat::Bgra8Unorm;
        let pipeline = render_pipeline(&device, config.format);
        Some(Self {
            surface,
            device,
            queue,
            config,
            pipeline,
            last: None,
        })
    }
    fn render(&mut self, f: Frame, width: u32, height: u32, scale: f32) -> Option<CString> {
        self.last = None;
        if width == 0 || height == 0 || scale <= 0. {
            return None;
        }
        if self.config.width != width || self.config.height != height {
            self.config.width = width;
            self.config.height = height;
            self.surface.configure(&self.device, &self.config);
        }
        let scene = Scene {
            mode: *Mode::ALL.get(f.mode)?,
            cam: Camera {
                angle: f.angle,
                zoom: f.zoom,
            },
            drives: f.drives,
            marks: f
                .items
                .into_iter()
                .enumerate()
                .map(|(index, i)| Mark {
                    index,
                    name: i.name,
                    size: i.size.max(1),
                    volume: i.volume,
                    color: Type::TYPES.get(i.kind).unwrap_or(&Type::Other).color(),
                    selected: index as i32 == f.selected,
                })
                .collect(),
        };
        let geo = scene.build(Size::new(width as f32 / scale, height as f32 / scale));
        let frame = self
            .surface
            .get_current_texture()
            .or_else(|_| {
                self.surface.configure(&self.device, &self.config);
                self.surface.get_current_texture()
            })
            .ok()?;
        let view = frame.texture.create_view(&Default::default());
        let buffer = self.device.create_buffer_init(&util::BufferInitDescriptor {
            label: None,
            contents: bytemuck::cast_slice(&geo.mesh),
            usage: BufferUsages::VERTEX,
        });
        let mut encoder = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                color_attachments: &[Some(RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: Operations {
                        load: LoadOp::Clear(Color::BLACK),
                        store: StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_vertex_buffer(0, buffer.slice(..));
            pass.draw(0..geo.mesh.len() as u32, 0..1);
        }
        self.queue.submit([encoder.finish()]);
        frame.present();
        let labels = CString::new(serde_json::to_vec(&geo.labels).ok()?).ok();
        self.last = Some(geo);
        labels
    }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn kds_new(layer: *mut c_void) -> *mut Renderer {
    catch_unwind(|| pollster::block_on(unsafe { Renderer::create(layer) }))
        .ok()
        .flatten()
        .map_or(ptr::null_mut(), |r| Box::into_raw(Box::new(r)))
}
#[unsafe(no_mangle)]
unsafe extern "C" fn kds_draw(
    renderer: &mut Renderer,
    json: *const c_char,
    width: u32,
    height: u32,
    scale: f32,
) -> *mut c_char {
    catch_unwind(AssertUnwindSafe(|| {
        let f = serde_json::from_slice(unsafe { CStr::from_ptr(json) }.to_bytes()).ok()?;
        renderer.render(f, width, height, scale)
    }))
    .ok()
    .flatten()
    .map_or(ptr::null_mut(), CString::into_raw)
}
#[unsafe(no_mangle)]
extern "C" fn kds_hit(renderer: &Renderer, x: f32, y: f32) -> i32 {
    renderer
        .last
        .as_ref()
        .and_then(|g| g.hit(Point::new(x, y)))
        .map_or(-1, |i| i as i32)
}
#[unsafe(no_mangle)]
unsafe extern "C" fn kds_type(name: *const c_char) -> i32 {
    let kind = Type::classify(Path::new(
        unsafe { CStr::from_ptr(name) }.to_str().unwrap_or(""),
    ));
    Type::TYPES.iter().position(|t| *t == kind).unwrap_or(6) as i32
}
#[unsafe(no_mangle)]
unsafe extern "C" fn kds_drop(p: *mut Renderer) {
    unsafe { drop(Box::from_raw(p)) }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn kds_free(p: *mut c_char) {
    unsafe { drop(CString::from_raw(p)) }
}
