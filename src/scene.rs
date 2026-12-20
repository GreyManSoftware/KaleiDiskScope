use crate::{Msg, bytes, gpu::Mesh, short};
use iced::{
    Color, Element, Event, Fill, Font, Point, Rectangle, Renderer, Size, Theme, alignment, mouse,
    widget::{canvas, shader, stack},
};
pub use kalei_core::{Camera, Mark, Mode, Scene};
use std::sync::Arc;
pub trait SceneView {
    fn view<'a>(self) -> Element<'a, Msg>;
}
impl SceneView for Scene {
    fn view<'a>(self) -> Element<'a, Msg> {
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
        Mesh(self.0.build(bounds.size()).mesh)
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
