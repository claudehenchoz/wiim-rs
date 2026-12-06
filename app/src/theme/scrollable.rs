//! Scrollbars: a thin `control` scroller on no rail, `muted` while hovered or dragged.
//! (Not in the mapping table, but every scrolling page needs one; iced's default would
//! bring in colours that aren't tokens.)

use super::palette;
use super::tokens::BORDER;
use iced::widget::container;
use iced::widget::scrollable::{AutoScroll, Rail, Scroller, Status, Style};
use iced::{Border, Color, Shadow, Theme};

pub fn thin(theme: &Theme, status: Status) -> Style {
    let p = palette(theme);
    let (v_hot, h_hot) = match status {
        Status::Active { .. } => (false, false),
        Status::Hovered {
            is_vertical_scrollbar_hovered: v,
            is_horizontal_scrollbar_hovered: h,
            ..
        } => (v, h),
        Status::Dragged {
            is_vertical_scrollbar_dragged: v,
            is_horizontal_scrollbar_dragged: h,
            ..
        } => (v, h),
    };
    let rail = |hot: bool| Rail {
        background: None,
        border: Border::default(),
        scroller: Scroller {
            background: if hot { p.muted } else { p.control }.into(),
            border: Border {
                radius: 2.0.into(),
                ..Border::default()
            },
        },
    };
    Style {
        container: container::Style::default(),
        vertical_rail: rail(v_hot),
        horizontal_rail: rail(h_hot),
        gap: None,
        auto_scroll: AutoScroll {
            background: p.surface.into(),
            border: Border {
                color: p.line,
                width: BORDER,
                radius: 999.0.into(),
            },
            shadow: Shadow {
                color: Color::TRANSPARENT,
                ..Shadow::default()
            },
            icon: p.muted,
        },
    }
}
