//! Dibuja la mascota "Bolitas" (spec de avisos y HUDs, 5.3; D101) sobre el
//! cuerpo del notch cerrado, de 150×30: dos ojos redondos con pupila,
//! mofletes en el coral del Pomodoro, ojos en arco al dormir y al saludar.

use crate::gfx::{TextStyle, Weight};
use crate::icons::Icon;
use crate::ui::Ui;
use notchi_core::geom::{palette, Color, Point, Rect};
use notchi_core::mascot::{Extra, Pose};
use windows::Foundation::Numerics::Matrix3x2;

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
/// Lo que baja para esconderse del todo, en altos del notch.
const HIDE: f32 = 0.8;
/// Dónde va lo que la acompaña, a un lado de la cara, y su tamaño.
const EXTRA_DX: f32 = 38.0;
const EXTRA_D: f32 = 10.0;

/// Lo que se ve junto a la cara, por donde va en `t` (0 a 1).
fn draw_extra(ui: &mut Ui, c: Point, extra: Extra, t: f32, hidden: f32) {
    // Aparece y se va sin saltos; la que se queda, con la mascota.
    let alpha = if extra.stays() {
        1.0 - hidden
    } else {
        (t.min(1.0 - t) * 6.0).clamp(0.0, 1.0)
    };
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
        // Tres puntos que se encienden por turnos.
        Extra::Dots => {
            for i in 0..3 {
                let lit = (1.0 - (t * 4.0 - i as f32 - 0.5).abs()).clamp(0.0, 1.0);
                let at = Point::new(c.x + EXTRA_DX - 4.0 + 5.0 * i as f32, c.y - 1.5 * lit);
                ui.c.fill_circle(at, 1.6, Color::white((0.35 + 0.6 * lit) * alpha));
            }
        }
        Extra::Page => icon(ui, Icon::File, c.x + EXTRA_DX, c.y, 13.0, Color::white(0.9)),
        // La raya crece debajo del lápiz.
        Extra::Pencil => {
            let ink = Color::hex(0xFF9F0A).with_alpha(alpha);
            let tip = Point::new(c.x + EXTRA_DX - 3.0 + 5.0 * t, c.y + 4.5);
            ui.c.line(tip, Point::new(tip.x + 5.0, tip.y - 8.0), ink, 2.4);
            let line = Color::white(0.55 * alpha);
            ui.c.line(Point::new(c.x + EXTRA_DX - 5.0, c.y + 6.5), Point::new(tip.x, c.y + 6.5), line, 1.2);
        }
        Extra::Prompt => {
            let (x, ink) = (c.x + EXTRA_DX - 5.0, Color::hex(0x30D158).with_alpha(alpha));
            ui.c.line(Point::new(x, c.y - 4.0), Point::new(x + 4.0, c.y), ink, 1.7);
            ui.c.line(Point::new(x + 4.0, c.y), Point::new(x, c.y + 4.0), ink, 1.7);
            if t < 0.6 {
                ui.c.line(Point::new(x + 6.5, c.y + 4.0), Point::new(x + 12.0, c.y + 4.0), ink, 1.7);
            }
        }
        Extra::Lens => {
            let (at, ink) = (
                Point::new(c.x + EXTRA_DX - 2.0 + 4.0 * t, c.y - 1.5),
                palette::WATER.with_alpha(alpha),
            );
            ui.c.arc(at, 3.8, 0.0, 1.0, ink, 1.6);
            ui.c.line(Point::new(at.x + 2.8, at.y + 2.8), Point::new(at.x + 6.0, at.y + 6.0), ink, 2.0);
        }
        Extra::Question => {
            let st = TextStyle::new(15.0).weight(Weight::Semibold);
            let st = st.color(palette::ORANGE.with_alpha(alpha)).center();
            ui.c.text("?", Rect::from_center(Point::new(c.x + EXTRA_DX, c.y), 16.0, 20.0), &st);
        }
    }
}

/// Un ojo cerrado: una línea que se curva hasta ◠ (`bend` 1) o ‿ (-1). Los
/// dos arcos son de un círculo de radio 6 cuyo centro queda fuera del ojo.
fn draw_lid(ui: &mut Ui, eye: Point, bend: f32, ink: Color) {
    const HALF: f32 = 5.1;
    const SAG: f32 = 2.8;
    let sag = SAG * bend.abs();
    if sag < 0.15 {
        ui.c.line(Point::new(eye.x - HALF, eye.y), Point::new(eye.x + HALF, eye.y), ink, ARC_W);
        return;
    }
    let r = (HALF * HALF + sag * sag) / (2.0 * sag);
    let sweep = 2.0 * (HALF / r).min(1.0).asin() / std::f32::consts::TAU;
    let (from, side) = if bend > 0.0 {
        (1.0 - sweep / 2.0, 1.0)
    } else {
        (0.5 - sweep / 2.0, -1.0)
    };
    // El punto más alto (o más bajo) queda a 1,5 dp del centro del ojo.
    let center = Point::new(eye.x, eye.y + side * (r - 1.5 * bend.abs()));
    ui.c.arc(center, r, from, sweep, ink, ARC_W);
}

/// Dibuja a la mascota ladeada y estirada como diga `pose`. Se estira desde
/// la barbilla: lo que pesa se queda abajo.
pub fn draw_mascot(ui: &mut Ui, body: Rect, pose: Pose) {
    if let Some((extra, t)) = pose.extra {
        draw_extra(ui, body.center(), extra, t, pose.hidden);
    }
    if pose.hidden > 0.0 {
        // Asomada al borde de abajo: lo que queda fuera del notch no se ve.
        ui.c.clip(body);
        let low = body.offset(0.0, HIDE * body.h * pose.hidden);
        draw_turned(ui, low, pose);
        ui.c.unclip();
    } else {
        draw_turned(ui, body, pose);
    }
}

fn draw_turned(ui: &mut Ui, body: Rect, pose: Pose) {
    if pose.tilt == 0.0 && pose.stretch == 0.0 {
        return draw_face(ui, body, pose);
    }
    let prev = ui.c.save_transform();
    let base = Point::new(body.center().x + pose.sway, body.center().y + CHEEK_DY + 2.0);
    let (sin, cos) = pose.tilt.to_radians().sin_cos();
    let (sx, sy) = (1.0 - 0.7 * pose.stretch, 1.0 + pose.stretch);
    let turn = Matrix3x2 {
        M11: sx * cos,
        M12: sx * sin,
        M21: -sy * sin,
        M22: sy * cos,
        M31: base.x - base.x * sx * cos + base.y * sy * sin,
        M32: base.y - base.x * sx * sin - base.y * sy * cos,
    };
    ui.c.restore_transform(turn * prev);
    draw_face(ui, body, pose);
    ui.c.restore_transform(prev);
}

fn draw_face(ui: &mut Ui, body: Rect, pose: Pose) {
    let c = Point::new(body.center().x + pose.sway, body.center().y + pose.bob);
    let cy = c.y - 1.0;
    let (open, bend) = pose.lids();
    let white = Color::white(0.96);
    for side in [-1.0f32, 1.0] {
        let ex = c.x + side * EYE_DX;
        if pose.brow > 0.0 {
            // Más altas por dentro: preocupación.
            let y = cy - EYE_R - 2.0;
            let ink = white.with_alpha(0.96 * pose.brow);
            ui.c.line(Point::new(ex - side * 3.5, y - 1.5), Point::new(ex + side * 3.5, y + 0.8), ink, 1.4);
        }
        if let Some(turns) = pose.spin.filter(|_| open < 0.15) {
            // Los ojos se cierran y se abren ya en espiral.
            let k = 1.0 - open / 0.15;
            ui.c.arc(Point::new(ex, cy), 4.8 * k, turns.fract(), 0.7, white, 1.4);
            ui.c.arc(Point::new(ex, cy), 2.2 * k, (turns + 0.45).fract(), 0.6, white, 1.3);
        } else if open < 0.15 {
            draw_lid(ui, Point::new(ex, cy), bend, white);
        } else {
            let r = EYE_R * (1.0 + 0.2 * pose.wide);
            let h = (2.0 * r * open).max(1.6);
            ui.c.fill_rrect(Rect::new(ex - r, cy - h / 2.0, 2.0 * r, h), r.min(h / 2.0), white);
            if open > 0.6 {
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
