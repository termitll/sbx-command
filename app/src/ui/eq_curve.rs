// SPDX-License-Identifier: GPL-2.0-or-later
// Copyright (C) 2026 termitll

//! Custom Cairo equalizer response curve renderer for the GTK4 Equalizer tab.

use std::cell::RefCell;
use std::rc::Rc;

use gtk4::prelude::*;
use gtk4::{DrawingArea, cairo};

use crate::model::{Ae7State, EQ_BAND_LABELS};

/// Builds a reactive `DrawingArea` rendering the 10-band EQ + preamp frequency response curve.
///
/// Each adjacent pair of band nodes is connected with cubic Bezier segments whose
/// control points sit at horizontal midpoints so curves have smooth horizontal tangents
/// through every control point (`-24..=+24 dB`).
pub fn build_eq_curve_widget(
    state: Rc<RefCell<Ae7State>>,
    is_dark: Rc<RefCell<bool>>,
) -> DrawingArea {
    let area = DrawingArea::new();
    area.set_content_height(210);
    area.set_hexpand(true);
    area.add_css_class("sbx-eq-canvas");

    area.set_draw_func(move |_area, cr: &cairo::Context, w, h| {
        let width = w as f64;
        let height = h as f64;
        let pad_x = 38.0;
        let pad_y = 22.0;
        let plot_w = (width - pad_x * 2.0).max(40.0);
        let plot_h = (height - pad_y * 2.0).max(40.0);
        let dark = *is_dark.borrow();

        // Background canvas
        if dark {
            cr.set_source_rgb(0.062, 0.075, 0.105);
        } else {
            cr.set_source_rgb(0.965, 0.972, 0.988);
        }
        let _ = cr.paint();

        // Subtle inner border
        if dark {
            cr.set_source_rgba(0.22, 0.26, 0.36, 0.45);
        } else {
            cr.set_source_rgba(0.76, 0.80, 0.88, 0.75);
        }
        cr.set_line_width(1.0);
        cr.rectangle(0.5, 0.5, width - 1.0, height - 1.0);
        let _ = cr.stroke();

        // Horizontal dB grid (+24, +12, 0, -12, -24)
        let db_levels = [24.0, 12.0, 0.0, -12.0, -24.0];
        for &db in &db_levels {
            let y = pad_y + ((24.0 - db) / 48.0) * plot_h;
            if db == 0.0 {
                if dark {
                    cr.set_source_rgba(0.62, 0.67, 0.78, 0.55);
                } else {
                    cr.set_source_rgba(0.32, 0.38, 0.50, 0.48);
                }
            } else if dark {
                cr.set_source_rgba(0.35, 0.39, 0.50, 0.22);
            } else {
                cr.set_source_rgba(0.55, 0.60, 0.70, 0.25);
            }
            cr.move_to(pad_x, y);
            cr.line_to(pad_x + plot_w, y);
            let _ = cr.stroke();

            if dark {
                cr.set_source_rgba(0.72, 0.76, 0.86, 0.80);
            } else {
                cr.set_source_rgba(0.28, 0.33, 0.44, 0.85);
            }
            cr.set_font_size(10.0);
            cr.move_to(6.0, y + 3.5);
            let _ = cr.show_text(&format!("{db:+.0}"));
        }

        // Vertical frequency grid + labels
        for (i, label) in EQ_BAND_LABELS.iter().enumerate() {
            let x = pad_x + (i as f64 / 9.0) * plot_w;
            if dark {
                cr.set_source_rgba(0.35, 0.39, 0.50, 0.22);
            } else {
                cr.set_source_rgba(0.55, 0.60, 0.70, 0.25);
            }
            cr.move_to(x, pad_y);
            cr.line_to(x, pad_y + plot_h);
            let _ = cr.stroke();

            if dark {
                cr.set_source_rgba(0.72, 0.76, 0.86, 0.82);
            } else {
                cr.set_source_rgba(0.28, 0.33, 0.44, 0.88);
            }
            cr.set_font_size(9.5);
            cr.move_to(x - 13.0, height - 5.0);
            let _ = cr.show_text(label);
        }

        let snapshot = state.borrow().clone();
        let active = snapshot.eq_on && !snapshot.direct_mode;

        // Hardware clamps the combined preamp + per-band gain to -24..=+24 dB.
        let mut pts = Vec::with_capacity(10);
        for (i, &band_db) in snapshot.eq_bands_db.iter().enumerate() {
            let total_db = (band_db + snapshot.eq_preamp_db).clamp(-24, 24) as f64;
            let x = pad_x + (i as f64 / 9.0) * plot_w;
            let y = pad_y + ((24.0 - total_db) / 48.0) * plot_h;
            pts.push((x, y));
        }

        if pts.len() == 10 {
            let zero_y = pad_y + 0.5 * plot_h;

            // Fill under curve using midpoint X control points for horizontal tangents at each band.
            cr.move_to(pts[0].0, zero_y);
            cr.line_to(pts[0].0, pts[0].1);
            for i in 0..9 {
                let p0 = pts[i];
                let p1 = pts[i + 1];
                let cx = (p0.0 + p1.0) * 0.5;
                cr.curve_to(cx, p0.1, cx, p1.1, p1.0, p1.1);
            }
            cr.line_to(pts[9].0, zero_y);
            cr.close_path();

            if active {
                if dark {
                    cr.set_source_rgba(0.92, 0.18, 0.25, 0.25);
                } else {
                    cr.set_source_rgba(0.84, 0.12, 0.18, 0.16);
                }
            } else {
                cr.set_source_rgba(0.55, 0.58, 0.65, 0.14);
            }
            let _ = cr.fill();

            // Stroke smooth curve
            cr.move_to(pts[0].0, pts[0].1);
            for i in 0..9 {
                let p0 = pts[i];
                let p1 = pts[i + 1];
                let cx = (p0.0 + p1.0) * 0.5;
                cr.curve_to(cx, p0.1, cx, p1.1, p1.0, p1.1);
            }
            cr.set_line_width(2.7);
            if active {
                if dark {
                    cr.set_source_rgb(0.96, 0.24, 0.30);
                } else {
                    cr.set_source_rgb(0.82, 0.11, 0.17);
                }
            } else {
                cr.set_source_rgb(0.52, 0.55, 0.62);
            }
            let _ = cr.stroke();

            // Control nodes with crisp halo
            for &(x, y) in &pts {
                cr.arc(x, y, 5.2, 0.0, std::f64::consts::TAU);
                if dark {
                    cr.set_source_rgb(0.062, 0.075, 0.105);
                } else {
                    cr.set_source_rgb(0.965, 0.972, 0.988);
                }
                let _ = cr.fill();

                cr.arc(x, y, 3.8, 0.0, std::f64::consts::TAU);
                if active {
                    if dark {
                        cr.set_source_rgb(1.0, 0.38, 0.42);
                    } else {
                        cr.set_source_rgb(0.85, 0.12, 0.18);
                    }
                } else {
                    cr.set_source_rgb(0.60, 0.63, 0.70);
                }
                let _ = cr.fill();
            }
        }
    });

    area
}
