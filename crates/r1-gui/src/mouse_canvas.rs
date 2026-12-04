use egui::{
    Align2, Color32, CornerRadius, CursorIcon, FontId, Pos2, Rect, Response, Sense, Stroke, Ui,
    Vec2,
};
use r1_protocol::{ButtonSlot, Keymap};

use crate::theme::{
    ACCENT_CRIMSON, BG_SURFACE, BG_TILE_HOVER, BORDER_SUBTLE, TEXT_MUTED, TEXT_PRIMARY,
};

#[derive(Clone, Copy)]
enum ZoneLabel<'a> {
    Text(&'a str),
    ArrowUp,
    ArrowDown,
}

#[derive(Clone, Copy)]
struct MouseZone<'a> {
    slot: ButtonSlot,
    rect: Rect,
    radii: CornerRadius,
    label: ZoneLabel<'a>,
    is_side: bool,
}

struct MouseCanvasLayout<'a> {
    body_rect: Rect,
    shell_radii: CornerRadius,
    zones: [MouseZone<'a>; 8],
}

fn compute_layout(canvas_rect: Rect) -> MouseCanvasLayout<'static> {
    let body_rect = Rect::from_center_size(
        canvas_rect.center() + Vec2::new(36.0, 4.0),
        Vec2::new(216.0, 344.0),
    );
    let shell_radii = CornerRadius {
        nw: 62,
        ne: 62,
        sw: 90,
        se: 90,
    };
    let cx = body_rect.center().x;

    let zones = [
        MouseZone {
            slot: ButtonSlot::Left,
            rect: Rect::from_min_max(
                Pos2::new(body_rect.left() + 10.0, body_rect.top() + 10.0),
                Pos2::new(cx - 26.0, body_rect.top() + 158.0),
            ),
            radii: CornerRadius {
                nw: 52,
                ne: 10,
                sw: 10,
                se: 10,
            },
            label: ZoneLabel::Text("1 - LMB"),
            is_side: false,
        },
        MouseZone {
            slot: ButtonSlot::Right,
            rect: Rect::from_min_max(
                Pos2::new(cx + 26.0, body_rect.top() + 10.0),
                Pos2::new(body_rect.right() - 10.0, body_rect.top() + 158.0),
            ),
            radii: CornerRadius {
                nw: 10,
                ne: 52,
                sw: 10,
                se: 10,
            },
            label: ZoneLabel::Text("2 - RMB"),
            is_side: false,
        },
        MouseZone {
            slot: ButtonSlot::ScrollUp,
            rect: Rect::from_center_size(
                Pos2::new(cx, body_rect.top() + 34.0),
                Vec2::new(32.0, 26.0),
            ),
            radii: CornerRadius::same(8),
            label: ZoneLabel::ArrowUp,
            is_side: false,
        },
        MouseZone {
            slot: ButtonSlot::Middle,
            rect: Rect::from_center_size(
                Pos2::new(cx, body_rect.top() + 70.0),
                Vec2::new(32.0, 32.0),
            ),
            radii: CornerRadius::same(8),
            label: ZoneLabel::Text("3"),
            is_side: false,
        },
        MouseZone {
            slot: ButtonSlot::ScrollDown,
            rect: Rect::from_center_size(
                Pos2::new(cx, body_rect.top() + 106.0),
                Vec2::new(32.0, 26.0),
            ),
            radii: CornerRadius::same(8),
            label: ZoneLabel::ArrowDown,
            is_side: false,
        },
        MouseZone {
            slot: ButtonSlot::DpiButton,
            rect: Rect::from_center_size(
                Pos2::new(cx, body_rect.top() + 140.0),
                Vec2::new(34.0, 24.0),
            ),
            radii: CornerRadius::same(8),
            label: ZoneLabel::Text("DPI"),
            is_side: false,
        },
        MouseZone {
            slot: ButtonSlot::SideForward,
            rect: Rect::from_min_max(
                Pos2::new(body_rect.left() - 74.0, body_rect.top() + 126.0),
                Pos2::new(body_rect.left() - 8.0, body_rect.top() + 174.0),
            ),
            radii: CornerRadius::same(8),
            label: ZoneLabel::Text("4 - Fwd"),
            is_side: true,
        },
        MouseZone {
            slot: ButtonSlot::SideBackward,
            rect: Rect::from_min_max(
                Pos2::new(body_rect.left() - 74.0, body_rect.top() + 186.0),
                Pos2::new(body_rect.left() - 8.0, body_rect.top() + 234.0),
            ),
            radii: CornerRadius::same(8),
            label: ZoneLabel::Text("5 - Back"),
            is_side: true,
        },
    ];

    MouseCanvasLayout {
        body_rect,
        shell_radii,
        zones,
    }
}

/// Interactive top-down Attack Shark R1 visual selector for button remapping.
pub fn draw_mouse_map(ui: &mut Ui, keymap: &Keymap, selected: &mut ButtonSlot) -> Response {
    let desired = Vec2::new(ui.available_width().max(360.0), 430.0);
    let (rect, response) = ui.allocate_exact_size(desired, Sense::hover());
    let painter = ui.painter_at(rect);

    let layout = compute_layout(rect);
    let body_rect = layout.body_rect;
    let cx = body_rect.center().x;

    // Outer ergonomic mouse shell.
    painter.rect(
        body_rect,
        layout.shell_radii,
        Color32::from_rgb(28, 32, 43),
        Stroke::new(2.0_f32, BORDER_SUBTLE),
        egui::StrokeKind::Middle,
    );

    // Subtle scroll-well recess outline around central buttons
    painter.rect_stroke(
        Rect::from_center_size(
            Pos2::new(cx, body_rect.top() + 88.0),
            Vec2::new(44.0, 144.0),
        ),
        14.0,
        Stroke::new(1.0_f32, Color32::from_rgb(42, 48, 62)),
        egui::StrokeKind::Middle,
    );

    // Subtle palm hump accent line
    painter.line_segment(
        [
            Pos2::new(body_rect.left() + 14.0, body_rect.top() + 174.0),
            Pos2::new(body_rect.right() - 14.0, body_rect.top() + 174.0),
        ],
        Stroke::new(1.0_f32, Color32::from_rgb(45, 52, 68)),
    );

    // Button hit zones aligned 1:1 with painted geometry
    for zone in layout.zones {
        let zrect = zone.rect;
        if zone.is_side {
            painter.line_segment(
                [
                    Pos2::new(zrect.right(), zrect.center().y),
                    Pos2::new(body_rect.left() + 1.0, zrect.center().y),
                ],
                Stroke::new(1.5_f32, BORDER_SUBTLE),
            );
        }

        let binding = keymap.get(zone.slot);
        let id = ui.make_persistent_id(("mouse_zone", zone.slot.index()));
        let zresp = ui
            .interact(zrect, id, Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text(format!(
                "{}\nCurrent: {}",
                zone.slot.label(),
                binding.display_label()
            ));
        if zresp.clicked() {
            *selected = zone.slot;
        }

        let is_selected = *selected == zone.slot;
        let is_hovered = zresp.hovered();
        let fill = if is_selected {
            ACCENT_CRIMSON.gamma_multiply(0.32)
        } else if is_hovered {
            BG_TILE_HOVER
        } else {
            BG_SURFACE
        };
        let stroke = if is_selected {
            Stroke::new(2.0_f32, ACCENT_CRIMSON)
        } else if is_hovered {
            Stroke::new(1.5_f32, Color32::from_rgb(170, 180, 200))
        } else {
            Stroke::new(1.0_f32, BORDER_SUBTLE)
        };
        let fg = if is_selected {
            Color32::WHITE
        } else {
            TEXT_PRIMARY
        };

        painter.rect(zrect, zone.radii, fill, stroke, egui::StrokeKind::Middle);
        match zone.label {
            ZoneLabel::Text(txt) => {
                let text_center = match zone.slot {
                    ButtonSlot::Left | ButtonSlot::Right => zrect.center() + Vec2::new(0.0, 8.0),
                    _ => zrect.center(),
                };
                painter.text(
                    text_center,
                    Align2::CENTER_CENTER,
                    txt,
                    FontId::proportional(11.5),
                    fg,
                );
            }
            ZoneLabel::ArrowUp => {
                let c = zrect.center();
                let pts = vec![
                    Pos2::new(c.x, c.y - 5.0),
                    Pos2::new(c.x + 6.0, c.y + 4.0),
                    Pos2::new(c.x - 6.0, c.y + 4.0),
                ];
                painter.add(egui::Shape::convex_polygon(pts, fg, Stroke::NONE));
            }
            ZoneLabel::ArrowDown => {
                let c = zrect.center();
                let pts = vec![
                    Pos2::new(c.x - 6.0, c.y - 4.0),
                    Pos2::new(c.x + 6.0, c.y - 4.0),
                    Pos2::new(c.x, c.y + 5.0),
                ];
                painter.add(egui::Shape::convex_polygon(pts, fg, Stroke::NONE));
            }
        }
    }

    // Current binding summary label inside lower palm area
    let cur_binding = keymap.get(*selected);
    painter.text(
        Pos2::new(cx, body_rect.bottom() - 86.0),
        Align2::CENTER_CENTER,
        selected.label(),
        FontId::proportional(14.0),
        TEXT_MUTED,
    );
    painter.text(
        Pos2::new(cx, body_rect.bottom() - 58.0),
        Align2::CENTER_CENTER,
        cur_binding.display_label(),
        FontId::proportional(15.0),
        ACCENT_CRIMSON,
    );

    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::FRAC_PI_2;

    fn point_inside_rounded_rect(p: Pos2, rect: Rect, radii: CornerRadius, margin: f32) -> bool {
        let r_nw = f32::from(radii.nw);
        let r_ne = f32::from(radii.ne);
        let r_sw = f32::from(radii.sw);
        let r_se = f32::from(radii.se);

        if p.x < rect.left() + margin
            || p.x > rect.right() - margin
            || p.y < rect.top() + margin
            || p.y > rect.bottom() - margin
        {
            return false;
        }

        // Check each rounded corner against its circle center shifted inward by `margin`.
        let nw_c = Pos2::new(rect.left() + r_nw, rect.top() + r_nw);
        if p.x < nw_c.x && p.y < nw_c.y && p.distance(nw_c) > r_nw - margin + 1e-3 {
            return false;
        }
        let ne_c = Pos2::new(rect.right() - r_ne, rect.top() + r_ne);
        if p.x > ne_c.x && p.y < ne_c.y && p.distance(ne_c) > r_ne - margin + 1e-3 {
            return false;
        }
        let sw_c = Pos2::new(rect.left() + r_sw, rect.bottom() - r_sw);
        if p.x < sw_c.x && p.y > sw_c.y && p.distance(sw_c) > r_sw - margin + 1e-3 {
            return false;
        }
        let se_c = Pos2::new(rect.right() - r_se, rect.bottom() - r_se);
        !(p.x > se_c.x && p.y > se_c.y && p.distance(se_c) > r_se - margin + 1e-3)
    }

    fn sample_rounded_rect_perimeter(rect: Rect, radii: CornerRadius) -> Vec<Pos2> {
        let mut pts = Vec::new();
        let corners = [
            (
                Pos2::new(
                    rect.left() + f32::from(radii.nw),
                    rect.top() + f32::from(radii.nw),
                ),
                f32::from(radii.nw),
                std::f32::consts::PI,
                std::f32::consts::PI + FRAC_PI_2,
            ),
            (
                Pos2::new(
                    rect.right() - f32::from(radii.ne),
                    rect.top() + f32::from(radii.ne),
                ),
                f32::from(radii.ne),
                std::f32::consts::PI + FRAC_PI_2,
                std::f32::consts::TAU,
            ),
            (
                Pos2::new(
                    rect.right() - f32::from(radii.se),
                    rect.bottom() - f32::from(radii.se),
                ),
                f32::from(radii.se),
                0.0,
                FRAC_PI_2,
            ),
            (
                Pos2::new(
                    rect.left() + f32::from(radii.sw),
                    rect.bottom() - f32::from(radii.sw),
                ),
                f32::from(radii.sw),
                FRAC_PI_2,
                std::f32::consts::PI,
            ),
        ];
        for (center, radius, start_ang, end_ang) in corners {
            for step in 0..=16 {
                let t = step as f32 / 16.0;
                let ang = start_ang + (end_ang - start_ang) * t;
                pts.push(Pos2::new(
                    center.x + radius * ang.cos(),
                    center.y + radius * ang.sin(),
                ));
            }
        }
        pts
    }

    #[test]
    fn all_interior_buttons_stay_strictly_inside_mouse_shell() {
        let canvas = Rect::from_min_size(Pos2::ZERO, Vec2::new(460.0, 430.0));
        let layout = compute_layout(canvas);

        for zone in layout.zones.iter().filter(|z| !z.is_side) {
            let perimeter = sample_rounded_rect_perimeter(zone.rect, zone.radii);
            for pt in perimeter {
                assert!(
                    point_inside_rounded_rect(pt, layout.body_rect, layout.shell_radii, 8.0),
                    "zone {:?} perimeter point {:?} leaks outside mouse shell {:?}",
                    zone.slot,
                    pt,
                    layout.body_rect
                );
            }
        }
    }

    #[test]
    fn no_mouse_button_hitboxes_overlap() {
        let canvas = Rect::from_min_size(Pos2::ZERO, Vec2::new(460.0, 430.0));
        let layout = compute_layout(canvas);
        for (i, a) in layout.zones.iter().enumerate() {
            for b in layout.zones.iter().skip(i + 1) {
                assert!(
                    !a.rect.intersects(b.rect),
                    "zones {:?} ({:?}) and {:?} ({:?}) overlap",
                    a.slot,
                    a.rect,
                    b.slot,
                    b.rect
                );
            }
        }
    }
}
