use crate::{
    Msg, bytes,
    gpu::{Mesh, Vertex},
    short,
};
use iced::{
    Color, Element, Event, Fill, Font, Point, Rectangle, Renderer, Size, Theme, alignment, mouse,
    widget::{canvas, shader, stack},
};
use std::{f32::consts::TAU, sync::Arc};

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
struct Geometry {
    size: Size,
    mesh: Mesh,
    faces: Vec<(usize, [P; 4])>,
    labels: Vec<(P, String, f32, bool)>,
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
            self.mesh.0.push(Vertex {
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
    fn hit(&self, q: Point) -> Option<usize> {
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
    fn build(&self, size: Size) -> Geometry {
        let mut g = Geometry {
            size,
            mesh: Mesh::default(),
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
                    g.label(pos, bytes(m.size), 13., true);
                }
            }
        }
        g
    }
    pub fn view<'a>(self) -> Element<'a, Msg> {
        let scene = Arc::new(self);
        stack![
            shader::Shader::new(Surface(scene.clone()))
                .width(Fill)
                .height(Fill),
            canvas::Canvas::new(Labels(scene)).width(Fill).height(Fill)
        ]
        .into()
    }
}
struct Surface(Arc<Scene>);
impl shader::Program<Msg> for Surface {
    type State = ();
    type Primitive = Mesh;
    fn draw(&self, _: &(), _: mouse::Cursor, bounds: Rectangle) -> Mesh {
        self.0.build(bounds.size()).mesh
    }
}
struct Labels(Arc<Scene>);
#[derive(Default)]
struct Interaction {
    drag: Option<(Point, Point)>,
    hover: Option<usize>,
}
impl canvas::Program<Msg> for Labels {
    type State = Interaction;
    fn update(
        &self,
        state: &mut Interaction,
        event: &Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<canvas::Action<Msg>> {
        let p = cursor.position_in(bounds);
        let send = |m| Some(canvas::Action::publish(m).and_capture());
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let p = p?;
                state.drag = Some((p, p));
                Some(canvas::Action::capture())
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                let (a, _) = state.drag.take()?;
                let p = p?;
                if a.distance(p) < 4. {
                    return send(Msg::Pick(self.0.build(bounds.size()).hit(p)?));
                }
                None
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                if let Some((a, b)) = state.drag
                    && let Some(p) = p
                    && a.distance(p) > 4.
                {
                    state.drag = Some((a, p));
                    state.hover = None;
                    return send(Msg::Camera((p.x - b.x) * 0.008, 1.));
                }
                let next = p.and_then(|p| self.0.build(bounds.size()).hit(p));
                if state.hover != next || next.is_some() {
                    state.hover = next;
                    Some(canvas::Action::request_redraw())
                } else {
                    None
                }
            }
            Event::Mouse(mouse::Event::WheelScrolled { delta }) if p.is_some() => {
                let y = match delta {
                    mouse::ScrollDelta::Lines { y, .. } => *y * 15.,
                    mouse::ScrollDelta::Pixels { y, .. } => *y,
                };
                send(Msg::Camera(0., (y * 0.005).exp()))
            }
            _ => None,
        }
    }
    fn draw(
        &self,
        state: &Interaction,
        renderer: &Renderer,
        _: &Theme,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let mut labels = self.0.build(bounds.size()).labels;
        if let (Some(id), Some(p)) = (state.hover, cursor.position_in(bounds))
            && let Some(m) = self.0.marks.iter().find(|m| m.index == id)
        {
            let x = p.x.clamp(145., (bounds.width - 145.).max(145.));
            labels.push((
                [x, if p.y < 44. { p.y + 31. } else { p.y - 27. }],
                format!("{}   ·   {}", short(&m.name, 23), bytes(m.size)),
                12.,
                true,
            ));
        }
        for ([x, y], content, size, plate) in labels {
            if plate {
                let w = content.chars().count() as f32 * size * 0.61 + 21.;
                frame.fill(
                    &canvas::Path::rounded_rectangle(
                        Point::new(x - w / 2., y - 13.),
                        Size::new(w, 26.),
                        6.into(),
                    ),
                    Color::from_rgba8(19, 32, 48, 0.96),
                );
            }
            frame.fill_text(canvas::Text {
                content,
                position: Point::new(x, y),
                size: size.into(),
                align_x: alignment::Horizontal::Center.into(),
                align_y: alignment::Vertical::Center,
                color: Color::from_rgb8(228, 243, 249),
                font: if plate {
                    Font::MONOSPACE
                } else {
                    Font::DEFAULT
                },
                ..Default::default()
            });
        }
        vec![frame.into_geometry()]
    }
    fn mouse_interaction(
        &self,
        state: &Interaction,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        if !cursor.is_over(bounds) {
            mouse::Interaction::default()
        } else if state.drag.is_some() {
            mouse::Interaction::Grabbing
        } else if state.hover.is_some() {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::Grab
        }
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
