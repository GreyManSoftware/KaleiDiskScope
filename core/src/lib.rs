use iced_core::{Color, Point, Size, color};
use std::f32::consts::TAU;
use std::{ffi::OsStr, path::Path};
#[cfg(target_os = "ios")]
mod ios;
pub fn bytes(n: u64) -> String {
    let mut n = n as f64;
    for unit in ["B", "KB", "MB", "GB", "TB", "PB"] {
        if n < 1000. {
            return if unit == "B" {
                format!("{n:.0} B")
            } else {
                format!("{n:.1} {unit}")
            };
        }
        n /= 1000.;
    }
    format!("{n:.1} EB")
}
pub fn short(s: &str, limit: usize) -> String {
    if s.chars().count() <= limit {
        s.to_owned()
    } else {
        let ell = limit.saturating_sub(1);
        let tail = ell.min(8).min(ell / 2);
        format!(
            "{}…{}",
            s.chars().take(ell - tail).collect::<String>(),
            s.chars().skip(s.chars().count() - tail).collect::<String>()
        )
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Type {
    #[default]
    All,
    Video,
    Disk,
    Archive,
    Data,
    Audio,
    Image,
    Other,
}
impl Type {
    pub const TYPES: [Self; 7] = [
        Self::Video,
        Self::Disk,
        Self::Archive,
        Self::Data,
        Self::Audio,
        Self::Image,
        Self::Other,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All types",
            Self::Video => "Video",
            Self::Disk => "Disk image",
            Self::Archive => "Archive",
            Self::Data => "Data",
            Self::Audio => "Audio",
            Self::Image => "Image",
            Self::Other => "Other",
        }
    }
    pub fn classify(path: &Path) -> Self {
        let ext = path
            .extension()
            .and_then(OsStr::to_str)
            .unwrap_or("")
            .to_ascii_lowercase();
        match ext.as_str() {
            "vhd" | "vhdx" | "iso" | "img" | "dmg" | "vmdk" | "vdi" | "qcow" | "qcow2"
            | "sparseimage" | "rawdisk" => Self::Disk,
            "zip" | "rar" | "7z" | "tar" | "gz" | "tgz" | "zst" | "bz2" | "xz" | "cab" | "pkg"
            | "jar" | "war" | "deb" | "rpm" => Self::Archive,
            "db" | "sqlite" | "sqlite3" | "bak" | "sql" | "bin" | "safetensors" | "gguf" | "pt"
            | "cache" | "parquet" | "csv" | "log" | "dat" | "json" | "pkl" => Self::Data,
            "mxf" | "webm" | "mkv" | "mov" | "mp4" | "m4v" | "avi" | "mts" | "wmv" | "mpg"
            | "mpeg" | "flv" | "ts" => Self::Video,
            "aiff" | "aif" | "ogg" | "wav" | "mp3" | "m4a" | "aac" | "flac" | "opus" => Self::Audio,
            "dng" | "cr2" | "nef" | "heic" | "jpg" | "jpeg" | "png" | "gif" | "svg" | "tiff"
            | "bmp" | "psd" | "webp" | "avif" => Self::Image,
            _ => Self::Other,
        }
    }
}
impl std::fmt::Display for Type {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.label())
    }
}
impl Type {
    pub fn color(self) -> Color {
        match self {
            Self::Video => color!(0x4bdfcd),
            Self::Disk => color!(0x9996ff),
            Self::Archive => color!(0xffac5f),
            Self::Data => color!(0x63acff),
            Self::Audio => color!(0xff86aa),
            Self::Image => color!(0xcedf76),
            _ => color!(0xabbad0),
        }
    }
}
use bytemuck::{Pod, Zeroable};
use wgpu::*;
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Vertex {
    pub pos: [f32; 2],
    pub uv: [f32; 2],
    pub color: [f32; 3],
    pub params: [f32; 4],
}
pub fn render_pipeline(device: &Device, format: TextureFormat) -> RenderPipeline {
    let module = device.create_shader_module(include_wgsl!("scene.wgsl"));
    device.create_render_pipeline(&RenderPipelineDescriptor{
            label:Some("KaleiDiskScope geometry"),layout:None,
            vertex:VertexState{module:&module,entry_point:Some("vs"),compilation_options:Default::default(),
                buffers:&[VertexBufferLayout{array_stride:size_of::<Vertex>() as u64,step_mode:VertexStepMode::Vertex,
                    attributes:&vertex_attr_array![0=>Float32x2,1=>Float32x2,2=>Float32x3,3=>Float32x4]}]},
            fragment:Some(FragmentState{module:&module,entry_point:Some("fs"),compilation_options:Default::default(),
                targets:&[Some(ColorTargetState{format,blend:None,write_mask:ColorWrites::ALL})]}),
            primitive:Default::default(), depth_stencil:None,multisample:Default::default(),multiview:None,cache:None,
        })
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    #[default]
    Prism,
    Skyline,
    Orbit,
}
impl Mode {
    pub const ALL: [Self; 3] = [Self::Prism, Self::Skyline, Self::Orbit];
    pub fn label(self) -> &'static str {
        match self {
            Self::Prism => "Prism",
            Self::Skyline => "Skyline",
            Self::Orbit => "Orbit",
        }
    }
}
#[derive(Clone, Copy)]
pub struct Camera {
    pub angle: f32,
    pub zoom: f32,
}
impl Default for Camera {
    fn default() -> Self {
        Self {
            angle: 0.,
            zoom: 1.,
        }
    }
}

type P = [f32; 2];
type Rgb = [f32; 3];
pub struct Mark {
    pub index: usize,
    pub size: u64,
    pub color: Color,
    pub selected: bool,
    pub name: String,
    pub volume: usize,
}
impl Mark {
    fn rgb(&self) -> Rgb {
        [self.color.r, self.color.g, self.color.b]
    }
}
pub struct Scene {
    pub mode: Mode,
    pub cam: Camera,
    pub marks: Vec<Mark>,
    pub drives: Vec<String>,
}
pub struct Geometry {
    size: Size,
    pub mesh: Vec<Vertex>,
    faces: Vec<(usize, [P; 4])>,
    pub labels: Vec<(P, String, f32, bool)>,
}
const UV: [P; 4] = [[0., 0.], [1., 0.], [1., 1.], [0., 1.]];
fn rect(x: f32, y: f32, w: f32, h: f32) -> [P; 4] {
    [[x, y], [x + w, y], [x + w, y + h], [x, y + h]]
}
fn shade(rgb: Rgb, f: f32) -> Rgb {
    rgb.map(|v| v * f)
}
impl Geometry {
    fn quad(&mut self, p: [P; 4], uv: [P; 4], color: Rgb, params: [f32; 4], id: Option<usize>) {
        if let Some(i) = id {
            self.faces.push((i, p))
        }
        for i in [0, 1, 2, 0, 2, 3] {
            self.mesh.push(Vertex {
                pos: [
                    2. * p[i][0] / self.size.width - 1.,
                    1. - 2. * p[i][1] / self.size.height,
                ],
                uv: uv[i],
                color,
                params,
            });
        }
    }
    pub fn hit(&self, q: Point) -> Option<usize> {
        self.faces
            .iter()
            .rev()
            .find(|(_, p)| {
                let mut neg = false;
                let mut pos = false;
                for j in 0..4 {
                    let [x, y] = p[j];
                    let [a, b] = p[(j + 1) % 4];
                    let d = (a - x) * (q.y - y) - (b - y) * (q.x - x);
                    neg |= d < 0.;
                    pos |= d > 0.;
                }
                neg != pos
            })
            .map(|(i, _)| *i)
    }
    fn label(&mut self, p: P, text: String, size: f32, plate: bool) {
        self.labels.push((p, text, size, plate))
    }
    fn disc(&mut self, marks: &[&Mark], center: P, r: f32, k: f32, angle: f32, orbit: bool) {
        let hole = if orbit { 0.19 } else { 0.36 };
        let total = marks.iter().map(|m| m.size.max(1) as f64).sum::<f64>();
        let mut a = angle;
        let mut slices = vec![];
        for m in marks {
            let span = TAU * (m.size.max(1) as f64 / total) as f32;
            slices.push((m, a, span));
            a += span;
        }
        // Draw the recessed walls before the glass, then lift the selection.
        for layer in 0..4 {
            for &(m, start, span) in &slices {
                if (layer >= 2) != m.selected {
                    continue;
                }
                let lift = if m.selected {
                    if orbit { 0.016 } else { 0.054 }
                } else {
                    0.
                };
                let mid = start + span * 0.5;
                let x = center[0] + r * lift * mid.cos();
                let y = center[1] + r * lift * (mid.sin() * k - 1.);
                let h = r * (if orbit { 0.097 } else { 0.064 } + lift);
                let point =
                    |t: f32, d: f32, z: f32| [x + r * d * t.cos(), y + r * d * k * t.sin() + z];
                let n = (span * 54.).ceil().max(1.) as usize;
                let gap = (0.8 / r).min(span * 0.11);
                let mat = if orbit { 3. } else { 1. };
                let sel = if m.selected { 1. } else { 0. };
                for i in 0..n {
                    let f = i as f32 / n as f32;
                    let g = (i + 1) as f32 / n as f32;
                    let a = start + gap + (span - gap * 2.) * f;
                    let b = start + gap + (span - gap * 2.) * g;
                    if layer % 2 == 0 {
                        let rgb = if orbit { [0.51, 0.61, 0.93] } else { m.rgb() };
                        if a.sin() > 0. {
                            self.quad(
                                [
                                    point(a, 1., h),
                                    point(b, 1., h),
                                    point(b, 1., 0.),
                                    point(a, 1., 0.),
                                ],
                                UV,
                                rgb,
                                [2., sel, a, b - a],
                                Some(m.index),
                            );
                        }
                        if i == 0 || i + 1 == n {
                            for t in [a, b] {
                                if (t == a && i != 0) || (t == b && i + 1 != n) {
                                    continue;
                                }
                                self.quad(
                                    [
                                        point(t, hole, h),
                                        point(t, 1., h),
                                        point(t, 1., 0.),
                                        point(t, hole, 0.),
                                    ],
                                    UV,
                                    rgb,
                                    [2., sel, t, 0.],
                                    Some(m.index),
                                );
                            }
                        }
                    } else {
                        self.quad(
                            [
                                point(a, hole, 0.),
                                point(b, hole, 0.),
                                point(b, 1., 0.),
                                point(a, 1., 0.),
                            ],
                            [[f, 0.], [g, 0.], [g, 1.], [f, 1.]],
                            m.rgb(),
                            [mat, sel, start, span],
                            Some(m.index),
                        );
                    }
                }
            }
        }
        let s = hole * r;
        self.quad(
            rect(center[0] - s, center[1] - s * k, 2. * s, 2. * s * k),
            rect(-1., -1., 2., 2.),
            [0.; 3],
            [4., 0., 0., 0.],
            None,
        );
    }
}
impl Scene {
    pub fn build(&self, size: Size) -> Geometry {
        let mut g = Geometry {
            size,
            mesh: Vec::new(),
            faces: vec![],
            labels: vec![],
        };
        let (w, h) = (size.width.max(1.), size.height.max(1.));
        let (x, y) = (w * 0.5, h * 0.49);
        let r = (w * 0.408).min(h * 0.468) * self.cam.zoom;
        let k = 0.827;
        let is_city = self.mode == Mode::Skyline;
        g.quad(
            rect(0., 0., w, h),
            rect(-x / r, -y / (r * k), w / r, h / (r * k)),
            [0.; 3],
            [0., if is_city { 1. } else { 0. }, 0., 0.],
            None,
        );
        if self.marks.is_empty() {
            return g;
        }
        let sel = self.marks.iter().find(|f| f.selected);
        if self.mode == Mode::Prism {
            let arr: Vec<_> = self.marks.iter().collect();
            g.disc(&arr, [x, y], r, k, -2.91 + self.cam.angle, false);
            if let Some(f) = sel {
                let s = bytes(f.size);
                let (n, u) = s.split_once(' ').unwrap_or((&s, ""));
                g.label(
                    [x, y - r * 0.035],
                    n.into(),
                    (r * 0.14).clamp(16., 46.),
                    false,
                );
                g.label(
                    [x, y + r * 0.095],
                    u.into(),
                    (r * 0.052).clamp(10., 16.),
                    false,
                );
            }
            return g;
        }
        let mut groups: Vec<(usize, Vec<&Mark>)> = vec![];
        for m in &self.marks {
            if let Some((_, items)) = groups.iter_mut().find(|(i, _)| *i == m.volume) {
                items.push(m)
            } else {
                groups.push((m.volume, vec![m]))
            }
        }
        // Limit the visible layers to keep each one pickable. Follow selection.
        let focus = groups
            .iter()
            .position(|(_, ms)| ms.iter().any(|m| m.selected))
            .unwrap_or(0);
        let start = (focus / 4) * 4;
        let groups = &groups[start..groups.len().min(start + 4)];
        let count = groups.len() as f32;
        if self.mode == Mode::Orbit {
            let k = if count == 1. { 0.5 } else { 0.264 };
            let r = (w * 0.409).min((h * 0.86) / (0.593 * (count - 1.) + 2. * k + 0.10))
                * self.cam.zoom;
            for (i, (d, marks)) in groups.iter().enumerate().rev() {
                let yy = y + (i as f32 - (count - 1.) * 0.5) * 0.593 * r - r * 0.029;
                g.disc(marks, [x, yy], r, k, -0.29 + self.cam.angle, true);
                let total = marks.iter().map(|m| m.size).sum();
                let label = format!("{}  ·  {}", short(&self.drives[*d], 17), bytes(total));
                let tx = (x - r + 24.).max(100.);
                g.label([tx, yy - r * k * 0.68], label, 12., true);
            }
        } else {
            // Orthographic projection of a grid with floors measured on one shared scale.
            let n = groups.iter().map(|(_, m)| m.len()).max().unwrap_or(1);
            let cols = ((n as f32 / count).sqrt().ceil() as usize).max(2);
            let rows = n.div_ceil(cols) as f32;
            let span = (cols as f32 + 0.8) * count - 0.8;
            let angle = std::f32::consts::FRAC_PI_4 + self.cam.angle;
            let (s, c) = angle.sin_cos();
            let unit = ((w - 90.) / (span * c.abs() + rows * s.abs()))
                .min((h * 0.96) / (span * s.abs() + rows * c.abs()))
                .min(86.)
                * self.cam.zoom;
            let project = |u: f32, v: f32, z: f32| {
                let (u, v) = (u - span * 0.5, v - rows * 0.5);
                [
                    x + unit * (u * c - v * s),
                    y + h * 0.12 + unit * 0.485 * (u * s + v * c) - z,
                ]
            };
            let mut blocks = vec![];
            for (i, (d, marks)) in groups.iter().enumerate() {
                let left = i as f32 * (cols as f32 + 0.8);
                let right = left + cols as f32;
                g.quad(
                    [
                        project(left, 0., 0.),
                        project(right, 0., 0.),
                        project(right, rows, 0.),
                        project(left, rows, 0.),
                    ],
                    UV,
                    [0.16, 0.23, 0.28],
                    [7., 0., 0., 0.],
                    None,
                );
                let mut anchor = project((left + right) * 0.5, if c > 0. { rows } else { 0. }, 0.);
                anchor[1] += 20.;
                anchor[0] = anchor[0].clamp(60., (w - 60.).max(60.));
                g.label(anchor, short(&self.drives[*d], 14), 11., true);
                for (j, f) in marks.iter().enumerate() {
                    let row = j / cols;
                    let col = (j + row * 3 + i) % cols;
                    let u = left + col as f32;
                    let v = row as f32;
                    blocks.push((project(u, v, 0.)[1], u, v, *f));
                }
            }
            blocks.sort_by(|a, b| a.0.total_cmp(&b.0));
            let max = self.marks.iter().map(|m| m.size).max().unwrap_or(1).max(1) as f32;
            for (_, u, v, m) in blocks {
                let z = 3. + (m.size as f32 / max) * h * 0.313 * self.cam.zoom;
                let color = m.rgb();
                let p = |z| {
                    [
                        project(u, v, z),
                        project(u + 0.922, v, z),
                        project(u + 0.922, v + 0.922, z),
                        project(u, v + 0.922, z),
                    ]
                };
                let a = p(z);
                let b = p(0.);
                let sel = if m.selected { 1. } else { 0. };
                for (i, sh) in [
                    (if s > 0. { 1 } else { 3 }, 0.73),
                    (if c > 0. { 2 } else { 0 }, 1.03),
                ] {
                    let j = (i + 1) % 4;
                    g.quad(
                        [a[i], a[j], b[j], b[i]],
                        UV,
                        shade(color, sh),
                        [5., sel, z / 5., 0.],
                        Some(m.index),
                    );
                }
                g.quad(a, UV, color, [6., sel, 0., 0.], Some(m.index));
                if m.selected {
                    let mut pos = project(u + 0.46, v + 0.46, z);
                    pos[1] = (pos[1] - 20.).max(17.);
                    let caption = format!(
                        "{}  ·  {}",
                        short(&m.name, if w < 450. { 16 } else { 22 }),
                        bytes(m.size)
                    );
                    let pad = (caption.chars().count() as f32 * 3.98 + 12.).min(w * 0.5);
                    pos[0] = pos[0].clamp(pad, w - pad);
                    g.label(pos, caption, 13., true);
                }
            }
        }
        g
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn projected_faces_select_files_across_views_and_rotations() {
        for mode in Mode::ALL {
            for angle in [0., 0.4, -0.65] {
                let scene = Scene {
                    mode,
                    cam: Camera { angle, zoom: 1. },
                    marks: (0..12)
                        .map(|index| Mark {
                            index,
                            size: (100 - index) as u64,
                            color: Color::WHITE,
                            selected: index == 0,
                            name: index.to_string(),
                            volume: index % 3,
                        })
                        .collect(),
                    drives: vec!["A".into(), "B".into(), "C".into()],
                };
                let g = scene.build(Size::new(760., 520.));
                let mut hits = std::collections::HashSet::new();
                for (_, face) in &g.faces {
                    let point = Point::new(
                        face.iter().map(|p| p[0] * 0.25).sum(),
                        face.iter().map(|p| p[1] * 0.25).sum(),
                    );
                    if let Some(idx) = g.hit(point) {
                        hits.insert(idx);
                    }
                }
                assert!(hits.len() >= 6, "{mode:?}: {hits:?}");
                assert!(g.hit(Point::new(3., 3.)).is_none());
            }
        }
    }
}
