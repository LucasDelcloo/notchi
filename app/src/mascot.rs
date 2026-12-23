//! Dibuja la mascota "Bolitas" (spec de avisos y HUDs, 5.3; D101) sobre el
//! cuerpo del notch cerrado, de 150×30: dos ojos redondos con pupila,
//! mofletes en el coral del Pomodoro, ojos en arco al dormir y al saludar.

use crate::gfx::TextStyle;
use crate::icons::Icon;
use crate::ui::Ui;
use notchi_core::geom::{palette, Color, Point, Rect};
use notchi_core::mascot::{Extra, Pose};

/// Distancia de cada ojo al centro, radio del ojo y de la pupila (dp).
const EYE_DX: f32 = 12.0;
const EYE_R: f32 = 5.3;
const PUPIL_R: f32 = 2.4;
/// Desplazamiento de la pupila: el de reposo y el de mirar a un lado.
const PUPIL_DX: f32 = 0.7;
const LOOK_DX: f32 = 1.3;
/// Mofletes: distancia al centro, bajada y tamaño.
const CHEEK_DX: f32 = 23.0;
const CHEEK_DY: f32 = 6.0;
const CHEEK_W: f32 = 5.4;
const CHEEK_H: f32 = 3.0;
/// Grosor de los ojos en arco y del ojo cerrado en un parpadeo.
const ARC_W: f32 = 1.8;

/// Lo que se desplaza la pupila hacia arriba o hacia abajo.
const LOOK_DY: f32 = 1.4;
/// La boca abierta, bajo los ojos.
const MOUTH_DY: f32 = 7.5;
const MOUTH_W: f32 = 6.0;
const MOUTH_H: f32 = 7.0;
/// Dónde va lo que la acompaña, a un lado de la cara, y su tamaño.
const EXTRA_DX: f32 = 38.0;
const EXTRA_D: f32 = 10.0;

/// Lo que se ve junto a la cara, por donde va en `t` (0 a 1).
fn draw_extra(ui: &mut Ui, c: Point, extra: Extra, t: f32) {
    // Aparece y se va sin saltos.
    let alpha = (t.min(1.0 - t) * 6.0).clamp(0.0, 1.0);
    let icon = |ui: &mut Ui, icon: Icon, x: f32, y: f32, d: f32, color: Color| {
        ui.c.icon(icon, Rect::from_center(Point::new(x, y), d, d), color.with_alpha(alpha));
    };
    let glyph = |ui: &mut Ui, s: &str, x: f32, y: f32, color: Color| {
        let st = TextStyle::new(11.0).color(color.with_alpha(alpha)).center();
        ui.c.text(s, Rect::from_center(Point::new(x, y), 16.0, 16.0), &st);
    };
    let up = c.y + 4.0 - 8.0 * t;
    match extra {
        // Cae en arco hasta la boca.
        Extra::Drop => {
            let y = c.y - 4.0 - 6.0 * (std::f32::consts::PI * t).sin() + 10.0 * t * t;
            icon(ui, Icon::Drop, c.x + EXTRA_DX * (1.0 - t), y, EXTRA_D - 3.0 * t, palette::WATER);
        }
        Extra::Star => {
            for side in [-1.0, 1.0] {
                glyph(ui, "\u{2605}", c.x + side * EXTRA_DX, up, Color::hex(0xFFD60A));
            }
        }
        Extra::Sweat => icon(ui, Icon::Drop, c.x + 32.0, c.y - 7.0 + 9.0 * t, 7.0, palette::WATER),
        Extra::Bolt => icon(ui, Icon::Bolt, c.x + EXTRA_DX, c.y, EXTRA_D, Color::hex(0x30D158)),
        Extra::Note => icon(ui, Icon::Music, c.x + EXTRA_DX, up, EXTRA_D, Color::white(0.9)),
        Extra::Heart => glyph(ui, "\u{2665}", c.x + EXTRA_DX, up, Color::hex(0xFF375F)),
    }
}

pub fn draw_mascot(ui: &mut Ui, body: Rect, pose: Pose) {
    if let Some((extra, t)) = pose.extra {
        draw_extra(ui, body.center(), extra, t);
    }
    let c = Point::new(body.center().x + pose.sway, body.center().y + pose.bob);
    let cy = c.y - 1.0;
    let white = Color::white(0.96);
    for side in [-1.0f32, 1.0] {
        let ex = c.x + side * EYE_DX;
        if pose.brow > 0.0 {
            // Más altas por dentro: preocupación.
            let y = cy - EYE_R - 2.0;
            let ink = white.with_alpha(0.96 * pose.brow);
            ui.c.line(Point::new(ex - side * 3.5, y - 1.5), Point::new(ex + side * 3.5, y + 0.8), ink, 1.4);
        }
        if let Some(turns) = pose.spin {
            ui.c.arc(Point::new(ex, cy), 4.8, turns.fract(), 0.7, white, 1.4);
            ui.c.arc(Point::new(ex, cy), 2.2, (turns + 0.45).fract(), 0.6, white, 1.3);
        } else if pose.smile > 0.5 {
            // ◠: la parte de arriba de un círculo cuyo centro queda debajo.
            ui.c.arc(Point::new(ex, cy + 4.5), 6.0, 0.84, 0.32, white, ARC_W);
        } else if pose.asleep > 0.5 {
            // ‿: la parte de abajo de un círculo cuyo centro queda encima.
            ui.c.arc(
                Point::new(ex, cy - 4.5),
                6.0,
                0.34,
                0.32,
                white.with_alpha(0.96 * pose.asleep),
                ARC_W,
            );
        } else if pose.open < 0.15 {
            ui.c.line(Point::new(ex - EYE_R, cy), Point::new(ex + EYE_R, cy), white, ARC_W);
        } else {
            let r = EYE_R * (1.0 + 0.2 * pose.wide);
            let h = (2.0 * r * pose.open).max(1.6);
            ui.c.fill_rrect(Rect::new(ex - r, cy - h / 2.0, 2.0 * r, h), r.min(h / 2.0), white);
            if pose.open > 0.6 {
                let px = ex + PUPIL_DX + pose.look * LOOK_DX;
                let py = cy + 0.5 + pose.look_y * LOOK_DY;
                ui.c.fill_circle(Point::new(px, py), PUPIL_R, Color::black(1.0));
            }
        }
        let cheek = Rect::from_center(Point::new(c.x + side * CHEEK_DX, cy + CHEEK_DY), CHEEK_W, CHEEK_H);
        ui.c.fill_rrect(cheek, CHEEK_H / 2.0, palette::FOCUS.with_alpha(pose.cheeks));
    }
    if pose.mouth > 0.05 {
        let (w, h) = (MOUTH_W * (0.6 + 0.4 * pose.mouth), MOUTH_H * pose.mouth);
        ui.c.fill_rrect(Rect::from_center(Point::new(c.x, cy + MOUTH_DY), w, h), w.min(h) / 2.0, white);
    }
    if pose.asleep > 0.99 {
        let st = TextStyle::new(8.0).color(Color::white(0.6));
        ui.c.text("z", Rect::new(c.x + 28.0, body.y + 1.0, 8.0, 10.0), &st);
    }
}
