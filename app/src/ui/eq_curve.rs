// SPDX-License-Identifier: GPL-2.0-or-later
// Copyright (C) 2026 termitll

//! Pure-Rust `iced::widget::canvas` frequency response curve renderer for the Equalizer tab.

use iced::alignment;
use iced::mouse;
use iced::widget::canvas::{self, Canvas, Geometry, Path, Stroke};
use iced::{Color, Element, Length, Pixels, Point, Rectangle, Renderer, Size, Theme};

use crate::model::EQ_BAND_LABELS;
use crate::ui::style::Message;

/// `Canvas` program rendering the 10-band EQ + preamp response curve via `tiny-skia`.
pub struct EqCurveProgram<'a> {
    pub bands_db: [i64; 10],
    pub preamp_db: i64,
    pub active: bool,
    pub dark: bool,
    pub cache: &'a canvas::Cache,
}

impl<'a> EqCurveProgram<'a> {
    pub fn view(self) -> Element<'a, Message> {
        Canvas::new(self)
            .width(Length::Fill)
            .height(Length::Fixed(210.0))
            .into()
    }
}

impl canvas::Program<Message> for EqCurveProgram<'_> {
    type State = ();

    fn draw(
        &self,
        _state: &(),
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let geom = self.cache.draw(renderer, bounds.size(), |frame| {
            let width = frame.width();
            let height = frame.height();
            let pad_x = 38.0_f32;
            let pad_y = 22.0_f32;
            let plot_w = (width - pad_x * 2.0).max(40.0);
            let plot_h = (height - pad_y * 2.0).max(40.0);

            let bg_color = if self.dark {
                Color::from_rgb(0.062, 0.075, 0.105)
            } else {
                Color::from_rgb(0.965, 0.972, 0.988)
            };
            frame.fill_rectangle(Point::ORIGIN, bounds.size(), bg_color);

            let border_color = if self.dark {
                Color::from_rgba(0.22, 0.26, 0.36, 0.45)
            } else {
                Color::from_rgba(0.76, 0.80, 0.88, 0.75)
            };
            let border_rect = Path::rectangle(
                Point::new(0.5, 0.5),
                Size::new((width - 1.0).max(1.0), (height - 1.0).max(1.0)),
            );
            frame.stroke(
                &border_rect,
                Stroke::default().with_color(border_color).with_width(1.0),
            );

            // Horizontal dB grid (+24, +12, 0, -12, -24)
            let db_levels = [24.0_f32, 12.0, 0.0, -12.0, -24.0];
            for db in db_levels {
                let y = pad_y + ((24.0 - db) / 48.0) * plot_h;
                let line_color = if db == 0.0 {
                    if self.dark {
                        Color::from_rgba(0.62, 0.67, 0.78, 0.55)
                    } else {
                        Color::from_rgba(0.32, 0.38, 0.50, 0.48)
                    }
                } else if self.dark {
                    Color::from_rgba(0.35, 0.39, 0.50, 0.22)
                } else {
                    Color::from_rgba(0.55, 0.60, 0.70, 0.25)
                };
                let grid_line = Path::line(Point::new(pad_x, y), Point::new(pad_x + plot_w, y));
                frame.stroke(
                    &grid_line,
                    Stroke::default().with_color(line_color).with_width(1.0),
                );

                let lbl_color = if self.dark {
                    Color::from_rgba(0.72, 0.76, 0.86, 0.80)
                } else {
                    Color::from_rgba(0.28, 0.33, 0.44, 0.85)
                };
                frame.fill_text(canvas::Text {
                    content: format!("{db:+.0}"),
                    position: Point::new(32.0, y),
                    color: lbl_color,
                    size: Pixels(10.0),
                    align_x: iced::widget::text::Alignment::Right,
                    align_y: alignment::Vertical::Center,
                    ..canvas::Text::default()
                });
            }

            // Vertical frequency grid + labels
            for (i, label) in EQ_BAND_LABELS.iter().enumerate() {
                let x = pad_x + (i as f32 / 9.0) * plot_w;
                let grid_color = if self.dark {
                    Color::from_rgba(0.35, 0.39, 0.50, 0.22)
                } else {
                    Color::from_rgba(0.55, 0.60, 0.70, 0.25)
                };
                let vline = Path::line(Point::new(x, pad_y), Point::new(x, pad_y + plot_h));
                frame.stroke(
                    &vline,
                    Stroke::default().with_color(grid_color).with_width(1.0),
                );

                let lbl_color = if self.dark {
                    Color::from_rgba(0.72, 0.76, 0.86, 0.82)
                } else {
                    Color::from_rgba(0.28, 0.33, 0.44, 0.88)
                };
                frame.fill_text(canvas::Text {
                    content: (*label).to_string(),
                    position: Point::new(x, height - 11.0),
                    color: lbl_color,
                    size: Pixels(9.5),
                    align_x: iced::widget::text::Alignment::Center,
                    align_y: alignment::Vertical::Center,
                    ..canvas::Text::default()
                });
            }

            let mut pts = Vec::with_capacity(10);
            for (i, &band_db) in self.bands_db.iter().enumerate() {
                let total_db = (band_db + self.preamp_db).clamp(-24, 24) as f32;
                let x = pad_x + (i as f32 / 9.0) * plot_w;
                let y = pad_y + ((24.0 - total_db) / 48.0) * plot_h;
                pts.push(Point::new(x, y));
            }

            if pts.len() == 10 {
                let zero_y = pad_y + 0.5 * plot_h;

                let fill_path = Path::new(|b| {
                    b.move_to(Point::new(pts[0].x, zero_y));
                    b.line_to(pts[0]);
                    for i in 0..9 {
                        let p0 = pts[i];
                        let p1 = pts[i + 1];
                        let cx = (p0.x + p1.x) * 0.5;
                        b.bezier_curve_to(Point::new(cx, p0.y), Point::new(cx, p1.y), p1);
                    }
                    b.line_to(Point::new(pts[9].x, zero_y));
                    b.close();
                });

                let fill_color = if self.active {
                    if self.dark {
                        Color::from_rgba(0.92, 0.18, 0.25, 0.25)
                    } else {
                        Color::from_rgba(0.84, 0.12, 0.18, 0.16)
                    }
                } else {
                    Color::from_rgba(0.55, 0.58, 0.65, 0.14)
                };
                frame.fill(&fill_path, fill_color);

                let stroke_path = Path::new(|b| {
                    b.move_to(pts[0]);
                    for i in 0..9 {
                        let p0 = pts[i];
                        let p1 = pts[i + 1];
                        let cx = (p0.x + p1.x) * 0.5;
                        b.bezier_curve_to(Point::new(cx, p0.y), Point::new(cx, p1.y), p1);
                    }
                });

                let stroke_color = if self.active {
                    if self.dark {
                        Color::from_rgb(0.96, 0.24, 0.30)
                    } else {
                        Color::from_rgb(0.82, 0.11, 0.17)
                    }
                } else {
                    Color::from_rgb(0.52, 0.55, 0.62)
                };
                frame.stroke(
                    &stroke_path,
                    Stroke::default().with_color(stroke_color).with_width(2.7),
                );

                let dot_color = if self.active {
                    if self.dark {
                        Color::from_rgb(1.0, 0.38, 0.42)
                    } else {
                        Color::from_rgb(0.85, 0.12, 0.18)
                    }
                } else {
                    Color::from_rgb(0.60, 0.63, 0.70)
                };

                for p in pts {
                    frame.fill(&Path::circle(p, 5.2), bg_color);
                    frame.fill(&Path::circle(p, 3.8), dot_color);
                }
            }
        });

        vec![geom]
    }
}
