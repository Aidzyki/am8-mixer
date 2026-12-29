use eframe::egui::{vec2, Color32, Painter, Pos2, Rect, Shape, Stroke};

#[derive(Clone, Copy)]
pub enum Icon {
    Wave,
    Speaker,
    Mic,
    Headphones,
    Down,
    Check,
    Refresh,
    Close,
    Apps,
    Music,
}

// 24 px grid. Drawing the symbols keeps the controls independent of icon fonts.
pub fn draw(p: &Painter, center: Pos2, kind: Icon, size: f32, color: Color32, muted: bool) {
    let scale = size / 24.;
    let pt = |x: f32, y: f32| center + vec2(x - 12., y - 12.) * scale;
    let stroke = Stroke::new((2.0 * scale).max(1.4), color);
    let line = |coords: &[(f32, f32)]| {
        p.add(Shape::line(
            coords.iter().map(|&(x, y)| pt(x, y)).collect(),
            stroke,
        ));
    };
    let arc = |x: f32, y: f32, r: f32, a: f32, b: f32| {
        let points = (0..=22)
            .map(|i| {
                let angle = (a + (b - a) * i as f32 / 22.).to_radians();
                pt(x + r * angle.cos(), y + r * angle.sin())
            })
            .collect();
        p.add(Shape::line(points, stroke));
    };
    let solid = |x: f32, y: f32, w: f32, h: f32, r: f32| {
        p.rect_filled(
            Rect::from_min_size(pt(x, y), vec2(w, h) * scale),
            r * scale,
            color,
        );
    };
    match kind {
        Icon::Wave => {
            for (i, h) in [7., 15., 22., 12., 6.].into_iter().enumerate() {
                solid(0.5 + i as f32 * 5., 12. - h / 2., 3., h, 1.5);
            }
        }
        Icon::Mic => {
            p.rect_stroke(
                Rect::from_min_max(pt(8.5, 2.), pt(15.5, 14.)),
                3.5 * scale,
                stroke,
            );
            arc(12., 10., 7.5, 0., 180.);
            line(&[(12., 18.), (12., 22.)]);
            line(&[(8., 22.), (16., 22.)]);
        }
        Icon::Speaker => {
            line(&[
                (3., 9.),
                (7., 9.),
                (12., 5.),
                (12., 19.),
                (7., 15.),
                (3., 15.),
                (3., 9.),
            ]);
            if !muted {
                arc(13., 12., 4., -53., 53.);
                arc(13., 12., 8., -50., 50.);
            }
        }
        Icon::Headphones => {
            arc(12., 12., 9., 180., 360.);
            solid(2., 11., 5., 9., 2.);
            solid(17., 11., 5., 9., 2.);
        }
        Icon::Down => line(&[(6., 9.), (12., 15.), (18., 9.)]),
        Icon::Check => line(&[(4., 12.), (10., 18.), (21., 6.)]),
        Icon::Refresh => {
            arc(12., 12., 8.5, -38., 233.);
            line(&[(14., 7.), (19.5, 7.), (19.5, 1.5)]);
        }
        Icon::Close => {
            line(&[(5., 5.), (19., 19.)]);
            line(&[(5., 19.), (19., 5.)]);
        }
        Icon::Apps => {
            for x in [3., 14.] {
                for y in [3., 14.] {
                    p.rect_stroke(
                        Rect::from_min_max(pt(x, y), pt(x + 7., y + 7.)),
                        1.7 * scale,
                        stroke,
                    );
                }
            }
        }
        Icon::Music => {
            line(&[(8., 17.), (8., 6.), (20., 3.), (20., 15.)]);
            line(&[(8., 10.), (20., 7.)]);
            for (x, y) in [(5.5, 18.), (17.5, 15.)] {
                p.circle_filled(pt(x, y), 3.3 * scale, color);
            }
        }
    }
    if muted {
        line(&[(3., 3.), (21., 21.)]);
    }
}
