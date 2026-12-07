//! Volume dial (compact remote): 28 ticks across 270°, a filled knob and an `accent` dot.
//! The scroll wheel and a vertical drag change the value. The dial follows the pointer
//! directly, with no easing.

use super::palette;
use super::tokens::{BORDER, dim};
use iced::mouse::{self, ScrollDelta};
use iced::widget::canvas::{self, Action, Event, Frame, Geometry, Path, Stroke};
use iced::{Element, Length, Point, Rectangle, Renderer, Theme, Vector};
use std::f32::consts::PI;

/// Pixels of vertical drag for the full range.
const DRAG_RANGE: f32 = 200.0;
/// Fraction of the range per wheel line.
const WHEEL_STEP: f32 = 0.02;

/// A dial for `value` in 0.0–1.0.
pub fn dial<'a, M: 'a>(value: f32, on_change: impl Fn(f32) -> M + 'a) -> Element<'a, M> {
    canvas::Canvas::new(Dial {
        value: value.clamp(0.0, 1.0),
        on_change: Box::new(on_change),
    })
    .width(Length::Fixed(dim::DIAL))
    .height(Length::Fixed(dim::DIAL))
    .into()
}

struct Dial<'a, M> {
    value: f32,
    on_change: Box<dyn Fn(f32) -> M + 'a>,
}

#[derive(Default)]
pub struct Drag {
    /// Pointer y and value when the drag started.
    start: Option<(f32, f32)>,
}

/// Angle (screen coordinates, clockwise from +x) of `t` in 0–1: from 135° (lower left)
/// over the top to 405° (lower right).
fn angle(t: f32) -> f32 {
    (135.0 + 270.0 * t) * PI / 180.0
}

impl<M> canvas::Program<M> for Dial<'_, M> {
    type State = Drag;

    fn update(
        &self,
        state: &mut Drag,
        event: &Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<Action<M>> {
        let change =
            |v: f32| Some(Action::publish((self.on_change)(v.clamp(0.0, 1.0))).and_capture());
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let pos = cursor.position_over(bounds)?;
                state.start = Some((pos.y, self.value));
                Some(Action::capture())
            }
            Event::Mouse(mouse::Event::CursorMoved { position }) => {
                let (y0, v0) = state.start?;
                change(v0 + (y0 - position.y) / DRAG_RANGE)
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                state.start.take().map(|_| Action::capture())
            }
            Event::Mouse(mouse::Event::WheelScrolled { delta }) if cursor.is_over(bounds) => {
                let lines = match delta {
                    ScrollDelta::Lines { y, .. } => *y,
                    ScrollDelta::Pixels { y, .. } => *y / 40.0,
                };
                change(self.value + lines * WHEEL_STEP)
            }
            _ => None,
        }
    }

    fn draw(
        &self,
        _state: &Drag,
        renderer: &Renderer,
        theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let p = palette(theme);
        let mut frame = Frame::new(renderer, bounds.size());
        let c = frame.center();
        let r = bounds.width.min(bounds.height) / 2.0;
        let at = |a: f32, radius: f32| c + Vector::new(a.cos() * radius, a.sin() * radius);

        // Ticks: `ink` up to the value, `control` after it.
        let n = dim::DIAL_TICKS;
        for i in 0..n {
            let t = i as f32 / (n - 1) as f32;
            let a = angle(t);
            let color = if t <= self.value + 1e-4 {
                p.ink
            } else {
                p.control
            };
            let half = dim::DIAL_TICK_WIDTH / 2.0;
            frame.stroke(
                &Path::line(at(a, r - half), at(a, r - half - dim::DIAL_TICK)),
                Stroke::default()
                    .with_color(color)
                    .with_width(dim::DIAL_TICK_WIDTH)
                    .with_line_cap(canvas::LineCap::Round),
            );
        }

        // Knob.
        let knob = r - dim::DIAL_KNOB_INSET;
        let circle = Path::circle(c, knob);
        frame.fill(&circle, p.surface);
        frame.stroke(
            &circle,
            Stroke::default().with_color(p.control).with_width(BORDER),
        );

        // Position dot.
        let dot: Point = at(angle(self.value), knob - dim::DIAL_DOT_INSET);
        frame.fill(&Path::circle(dot, dim::DOT), p.accent);

        vec![frame.into_geometry()]
    }

    fn mouse_interaction(
        &self,
        state: &Drag,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        if state.start.is_some() {
            mouse::Interaction::Grabbing
        } else if cursor.is_over(bounds) {
            mouse::Interaction::Grab
        } else {
            mouse::Interaction::default()
        }
    }
}
