//! Dibuja la mascota (spec de avisos y HUDs, 5.3; D101) sobre el cuerpo del
//! notch cerrado, de 150×30. "Bolitas" son dos ojos redondos con pupila y
//! mofletes en el coral del Pomodoro, en arco al dormir y al saludar. Las
//! demás ponen otra cara a la misma `Pose`, así que todas saben hacer lo
//! mismo.

use std::cell::Cell;

use crate::gfx::{TextStyle, Weight};
use crate::icons::Icon;
use crate::ui::Ui;
use notchi_core::geom::{palette, Color, Point, Rect};
use notchi_core::mascot::{Extra, Pose};
use notchi_core::settings::{MascotKind, MascotLook, MascotTint};
use notchi_core::svgpath::Seg;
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
/// Lo que baja para esconderse del todo, en altos del notch; las que son más
/// altas que dos ojos, algo más.
const HIDE: f32 = 0.8;
const HIDE_TALL: f32 = 0.95;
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
/// Con `k`, todo eso a escala.
fn draw_lid(ui: &mut Ui, eye: Point, bend: f32, ink: Color, k: f32) {
    let half = 5.1 * k;
    let sag = 2.8 * k * bend.abs();
    let width = ARC_W * k.max(0.75);
    if sag < 0.15 {
        ui.c.line(Point::new(eye.x - half, eye.y), Point::new(eye.x + half, eye.y), ink, width);
        return;
    }
    let r = (half * half + sag * sag) / (2.0 * sag);
    let sweep = 2.0 * (half / r).min(1.0).asin() / std::f32::consts::TAU;
    let (from, side) = if bend > 0.0 {
        (1.0 - sweep / 2.0, 1.0)
    } else {
        (0.5 - sweep / 2.0, -1.0)
    };
    // El punto más alto (o más bajo) queda a 1,5 dp del centro del ojo.
    let center = Point::new(eye.x, eye.y + side * (r - 1.5 * k * bend.abs()));
    ui.c.arc(center, r, from, sweep, ink, width);
}

/// Un ojo mareado, a escala `k`: se abre ya en espiral.
fn draw_spiral(ui: &mut Ui, eye: Point, turns: f32, ink: Color, k: f32) {
    ui.c.arc(eye, 4.8 * k, turns.fract(), 0.7, ink, 1.4);
    ui.c.arc(eye, 2.2 * k, (turns + 0.45).fract(), 0.6, ink, 1.3);
}

/// Una ceja, más alta por dentro: preocupación. `side` es -1 o 1.
fn draw_brow(ui: &mut Ui, at: Point, side: f32, ink: Color, k: f32) {
    let (out, inside) = (at.x + side * 3.5 * k, at.x - side * 3.5 * k);
    ui.c.line(Point::new(inside, at.y - 1.5 * k), Point::new(out, at.y + 0.8 * k), ink, 1.4);
}

thread_local! {
    /// La que eligió el usuario.
    static CHOSEN: Cell<(MascotKind, MascotTint)> = const { Cell::new((MascotKind::Bolitas, MascotTint::Own)) };
}

/// Cuál es la mascota. Se dice una vez por fotograma y no a cada uno que la
/// dibuja (el notch, un aviso): no tienen por qué saber que hay varias.
pub fn choose(look: &MascotLook) {
    CHOSEN.set((look.kind, look.tint));
}

/// El color; `None`, los suyos de siempre.
pub fn tint_color(tint: MascotTint) -> Option<Color> {
    Some(match tint {
        MascotTint::Own => return None,
        MascotTint::White => Color::white(0.96),
        MascotTint::Orange => Color::hex(0xFF8A3D),
        MascotTint::Yellow => Color::hex(0xFFD24A),
        MascotTint::Green => Color::hex(0x4FD582),
        MascotTint::Blue => Color::hex(0x5AAEFF),
        MascotTint::Purple => Color::hex(0xB28DFF),
        MascotTint::Pink => Color::hex(0xFF85BC),
    })
}

/// El segundo color, para que no sea toda del mismo: los ojos de Pixel, el
/// lazo de Buh. Contrasta con el primero.
fn accent(tint: MascotTint) -> Color {
    Color::hex(match tint {
        MascotTint::Own | MascotTint::Orange => 0x64D2FF,
        MascotTint::White | MascotTint::Purple => 0x6FE8B7,
        MascotTint::Yellow => 0xB28DFF,
        MascotTint::Green | MascotTint::Blue => 0xFFD24A,
        MascotTint::Pink => 0x8FE3FF,
    })
}

/// Lo pequeño que en las de siempre es coral: con un color parecido, amarillo.
fn spark(tint: MascotTint) -> Color {
    match tint {
        MascotTint::Orange | MascotTint::Pink => Color::hex(0xFFD24A),
        _ => palette::FOCUS,
    }
}

/// Los mofletes de Buh, sobre su propio color.
fn blush(tint: MascotTint) -> Color {
    match tint {
        MascotTint::Orange | MascotTint::Pink => Color::hex(0xD63A2B),
        _ => palette::FOCUS,
    }
}

/// Dibuja a la mascota ladeada y estirada como diga `pose`. Se estira desde
/// la barbilla: lo que pesa se queda abajo.
pub fn draw_mascot(ui: &mut Ui, body: Rect, pose: Pose) {
    let (kind, tint) = CHOSEN.get();
    draw_look(ui, body, pose, kind, tint);
}

/// Como `draw_mascot`, con la que se diga (las miniaturas de los ajustes).
pub fn draw_look(ui: &mut Ui, body: Rect, pose: Pose, kind: MascotKind, tint: MascotTint) {
    if let Some((extra, t)) = pose.extra {
        draw_extra(ui, body.center(), extra, t, pose.hidden);
    }
    if pose.hidden > 0.0 {
        // Asomada al borde de abajo: lo que queda fuera del notch no se ve.
        ui.c.clip(body);
        let hide = if kind == MascotKind::Bolitas { HIDE } else { HIDE_TALL };
        let low = body.offset(0.0, hide * body.h * pose.hidden);
        draw_turned(ui, low, pose, kind, tint);
        ui.c.unclip();
    } else {
        draw_turned(ui, body, pose, kind, tint);
    }
}

fn draw_turned(ui: &mut Ui, body: Rect, pose: Pose, kind: MascotKind, tint: MascotTint) {
    if pose.tilt == 0.0 && pose.stretch == 0.0 {
        return draw_face(ui, body, pose, kind, tint);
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
    draw_face(ui, body, pose, kind, tint);
    ui.c.restore_transform(prev);
}

fn draw_face(ui: &mut Ui, body: Rect, pose: Pose, kind: MascotKind, tint: MascotTint) {
    let c = Point::new(body.center().x + pose.sway, body.center().y + pose.bob);
    match kind {
        MascotKind::Bolitas => draw_bolitas(ui, c, pose, tint),
        MascotKind::Michi => draw_michi(ui, c, pose, tint),
        MascotKind::Pixel => draw_pixel(ui, c, pose, tint),
        MascotKind::Buh => draw_buh(ui, c, pose, tint),
    }
    if pose.asleep > 0.99 {
        let st = TextStyle::new(8.0).color(Color::white(0.6));
        ui.c.text("z", Rect::new(c.x + 28.0, body.y + 1.0, 8.0, 10.0), &st);
    }
}

fn draw_bolitas(ui: &mut Ui, c: Point, pose: Pose, tint: MascotTint) {
    let cy = c.y - 1.0;
    let (open, bend) = pose.lids();
    // Con color, lo son el iris y lo que se ve con los ojos cerrados.
    let iris = tint_color(tint);
    let (white, line) = (Color::white(0.96), iris.unwrap_or(Color::white(0.96)));
    for side in [-1.0f32, 1.0] {
        let ex = c.x + side * EYE_DX;
        if pose.brow > 0.0 {
            let ink = line.with_alpha(line.a * pose.brow);
            draw_brow(ui, Point::new(ex, cy - EYE_R - 2.0), side, ink, 1.0);
        }
        if let Some(turns) = pose.spin.filter(|_| open < 0.15) {
            // Los ojos se cierran y se abren ya en espiral.
            draw_spiral(ui, Point::new(ex, cy), turns, line, 1.0 - open / 0.15);
        } else if open < 0.15 {
            draw_lid(ui, Point::new(ex, cy), bend, line, 1.0);
        } else {
            let r = EYE_R * (1.0 + 0.2 * pose.wide);
            let h = (2.0 * r * open).max(1.6);
            ui.c.fill_rrect(Rect::new(ex - r, cy - h / 2.0, 2.0 * r, h), r.min(h / 2.0), white);
            if open > 0.6 {
                let px = ex + PUPIL_DX + pose.look * LOOK_DX;
                let py = cy + 0.5 + pose.look_y * LOOK_DY;
                if let Some(iris) = iris {
                    ui.c.fill_circle(Point::new(px, py), PUPIL_R + 1.5, iris);
                }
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
}

/// Michi, la gata: ojos ámbar con la pupila en raya, que se le abre del
/// susto, y orejas que van hacia donde mira y caen al dormir.
fn draw_michi(ui: &mut Ui, c: Point, pose: Pose, tint: MascotTint) {
    const EYE: f32 = 4.9;
    let cy = c.y + 2.2;
    let (open, bend) = pose.lids();
    let white = Color::white(0.96);
    let fur = tint_color(tint).unwrap_or(white);
    // Con el pelaje de un color cálido, los ojos ámbar no se verían.
    let amber = match tint {
        MascotTint::Orange | MascotTint::Yellow => Color::hex(0xA8E05F),
        _ => Color::hex(0xFFC857),
    };
    // Lo de dentro de las orejas: rosa claro si el pelaje ya es cálido.
    let inner = match tint {
        MascotTint::Orange | MascotTint::Pink => Color::hex(0xFFE3D3),
        _ => palette::FOCUS,
    };
    let turned = pose.look * 1.2;
    for side in [-1.0f32, 1.0] {
        let ear = |inner: f32, outer: f32, tip: f32, base: f32| {
            let tip_x = c.x + side * (15.0 + 2.5 * pose.asleep) + turned;
            let tip_y = cy - tip - 1.2 * pose.wide + 4.0 * pose.asleep;
            let (inner, outer) = (c.x + side * inner, c.x + side * outer);
            [
                Seg::MoveTo(inner, cy - base),
                Seg::QuadTo((inner + tip_x) / 2.0, cy - base - 3.5, tip_x, tip_y),
                Seg::QuadTo(outer + side * 0.6, (tip_y + cy - base) / 2.0, outer, cy - base + 2.5),
                Seg::QuadTo((inner + outer) / 2.0, cy - base - 1.0, inner, cy - base),
                Seg::Close,
            ]
        };
        ui.c.path(&ear(6.0, 18.5, 13.8, 6.4), Some(fur), Some((fur, 0.8)));
        ui.c.path(&ear(10.0, 16.6, 11.0, 7.0), Some(inner.with_alpha(0.85)), None);
        let ex = c.x + side * 9.8;
        let eye = Point::new(ex, cy + 0.6);
        if pose.brow > 0.0 {
            let at = Point::new(ex, eye.y - EYE - 1.2);
            draw_brow(ui, at, side, amber.with_alpha(pose.brow), 0.9);
        }
        if let Some(turns) = pose.spin.filter(|_| open < 0.15) {
            draw_spiral(ui, eye, turns, amber, 0.95 * (1.0 - open / 0.15));
        } else if open < 0.15 {
            draw_lid(ui, eye, bend, amber, 0.92);
        } else {
            let r = EYE * (1.0 + 0.16 * pose.wide);
            let h = (2.0 * r * open).max(1.6);
            ui.c.fill_rrect(Rect::new(ex - r, eye.y - h / 2.0, 2.0 * r, h), r.min(h / 2.0), amber);
            if open > 0.5 {
                let at = Point::new(ex + pose.look * 1.5, eye.y + pose.look_y * 1.2);
                let (w, h) = (2.1 + 3.4 * pose.wide, (7.2 * open).min(h - 1.0));
                ui.c.fill_rrect(Rect::from_center(at, w, h), w / 2.0, Color::black(1.0));
            }
        }
        let hair = white.with_alpha((0.8 * pose.cheeks).min(1.0));
        let droop = 1.5 * pose.asleep - 1.2 * pose.smile;
        for (y, end) in [(3.6, 2.2), (5.8, 6.6)] {
            let from = Point::new(c.x + side * 17.5, cy + y);
            ui.c.line(from, Point::new(c.x + side * 25.0, cy + end + droop), hair, 1.0);
        }
    }
    let (nx, ny) = (c.x + pose.look * 0.6, cy + 4.6);
    let nose = [
        Seg::MoveTo(nx - 2.0, ny),
        Seg::QuadTo(nx, ny - 0.8, nx + 2.0, ny),
        Seg::QuadTo(nx + 1.2, ny + 1.8, nx, ny + 2.0),
        Seg::QuadTo(nx - 1.2, ny + 1.8, nx - 2.0, ny),
        Seg::Close,
    ];
    ui.c.path(&nose, Some(palette::FOCUS), None);
    if pose.mouth > 0.05 {
        let (w, h) = (3.0 + 2.0 * pose.mouth, 4.4 * pose.mouth);
        ui.c.fill_rrect(Rect::new(nx - w / 2.0, ny + 2.4, w, h), w.min(h) / 2.0, white);
    } else {
        for side in [-1.0, 1.0] {
            ui.c.arc(Point::new(nx + side * 1.7, ny + 2.2), 1.7, 0.25, 0.5, white.with_alpha(0.8), 1.0);
        }
    }
}

/// Pixel, el robot: los ojos son la pantalla, y la luz de la antena dice lo
/// que hay.
fn draw_pixel(ui: &mut Ui, c: Point, pose: Pose, tint: MascotTint) {
    let cy = c.y + 1.6;
    let (open, bend) = pose.lids();
    let white = tint_color(tint).unwrap_or(Color::white(0.92));
    let screen = accent(tint);
    let head = Rect::from_center(Point::new(c.x, cy), 42.0, 18.0);
    ui.c.stroke_rrect(head, 6.0, white, 1.6);
    let light = match pose.extra {
        Some((Extra::Question, _)) => palette::ORANGE,
        Some((Extra::Heart, _)) => Color::hex(0xFF375F),
        Some((Extra::Sweat, _)) => palette::RED,
        Some((Extra::Bolt | Extra::Prompt, _)) => Color::hex(0x30D158),
        _ => screen,
    };
    let tip = Point::new(c.x - pose.look * 1.2, head.y - 3.6);
    ui.c.line(Point::new(c.x, head.y), tip, white, 1.4);
    ui.c.fill_circle(tip, 1.9 + 0.5 * pose.wide, light.with_alpha(1.0 - 0.65 * pose.asleep));
    let ink = screen.with_alpha(1.0 - 0.35 * pose.asleep);
    for side in [-1.0f32, 1.0] {
        let eye = Point::new(c.x + side * 9.0 + pose.look * 2.4, cy - 0.8 + pose.look_y * 1.6);
        if pose.brow > 0.0 {
            draw_brow(ui, Point::new(eye.x, cy - 6.2), side, ink.with_alpha(pose.brow), 0.85);
        }
        if let Some(turns) = pose.spin.filter(|_| open < 0.15) {
            draw_spiral(ui, eye, turns, ink, 0.9 * (1.0 - open / 0.15));
        } else if open < 0.15 {
            // ^ si sonríe, casi una raya si duerme.
            let (mid, end) = if bend > 0.0 {
                (-2.2 * bend, 1.6 * bend)
            } else {
                (-0.7 * bend, 0.7 * bend)
            };
            for s in [-1.0, 1.0] {
                ui.c.line(Point::new(eye.x + s * 4.0, eye.y + end), Point::new(eye.x, eye.y + mid), ink, 2.0);
            }
        } else {
            let k = 1.0 + 0.14 * pose.wide;
            let at = Rect::from_center(eye, 7.6 * k, (8.6 * k * open).max(2.0));
            ui.c.fill_rrect(at, (at.h / 2.0).min(2.2), ink);
        }
        let bolt = Rect::from_center(Point::new(c.x + side * 23.6, cy), 2.6, 7.0);
        ui.c.fill_rrect(bolt, 1.3, spark(tint).with_alpha(pose.cheeks));
    }
    let talk = Rect::from_center(
        Point::new(c.x + pose.look, cy + 5.9),
        5.0 + 2.0 * pose.mouth,
        1.2 + 2.2 * pose.mouth,
    );
    ui.c.fill_rrect(talk, talk.h / 2.0, ink.with_alpha(0.55 + 0.4 * pose.mouth));
}

/// Buh, el fantasma: todo él es la cara.
fn draw_buh(ui: &mut Ui, c: Point, pose: Pose, tint: MascotTint) {
    const HALF: f32 = 12.0;
    let cy = c.y + 0.4;
    let (open, bend) = pose.lids();
    let (left, right) = (c.x - HALF, c.x + HALF);
    let (top, bottom) = (cy - 11.4, cy + 10.2);
    // Tres ondas abajo, que se quedan atrás cuando mira a un lado.
    let trail = -1.6 * pose.look;
    let mut sheet = vec![
        Seg::MoveTo(left + trail, bottom),
        Seg::QuadTo(left, bottom - 5.0, left, top + HALF),
        Seg::ArcTo(HALF, HALF, 0.0, false, true, right, top + HALF),
        Seg::QuadTo(right, bottom - 5.0, right + trail, bottom),
    ];
    for i in 0..3 {
        let from = right + trail - 8.0 * i as f32;
        sheet.push(Seg::QuadTo(from - 4.0, bottom - 5.5, from - 8.0, bottom));
    }
    sheet.push(Seg::Close);
    let white = tint_color(tint).unwrap_or(Color::white(0.96));
    ui.c.path(&sheet, Some(white), Some((white, 1.0)));
    let dark = Color::black(1.0);
    if tint != MascotTint::Own {
        // Un lazo, que se mueve menos que la cara.
        let (x, y) = (c.x + pose.look * 1.2, cy + 6.0);
        let mut bow = Vec::new();
        for side in [-1.0f32, 1.0] {
            bow.extend([
                Seg::MoveTo(x, y),
                Seg::LineTo(x + side * 4.6, y - 2.5),
                Seg::QuadTo(x + side * 5.4, y, x + side * 4.6, y + 2.5),
                Seg::Close,
            ]);
        }
        let color = accent(tint);
        ui.c.path(&bow, Some(color), Some((color, 0.6)));
        ui.c.fill_circle(Point::new(x, y), 1.4, dark.with_alpha(0.55));
    }
    let face = Point::new(c.x + pose.look * 2.6, cy - 2.4 + pose.look_y * 1.8);
    for side in [-1.0f32, 1.0] {
        let eye = Point::new(face.x + side * 4.7, face.y);
        if pose.brow > 0.0 {
            draw_brow(ui, Point::new(eye.x, eye.y - 5.0), side, dark.with_alpha(pose.brow), 0.6);
        }
        if let Some(turns) = pose.spin.filter(|_| open < 0.15) {
            draw_spiral(ui, eye, turns, dark, 0.62 * (1.0 - open / 0.15));
        } else if open < 0.15 {
            draw_lid(ui, eye, bend, dark, 0.6);
        } else {
            let k = 1.0 + 0.2 * pose.wide;
            let at = Rect::from_center(eye, 4.4 * k, (6.2 * k * open).max(1.4));
            ui.c.fill_rrect(at, at.w.min(at.h) / 2.0, dark);
            if tint != MascotTint::Own && open > 0.6 {
                ui.c.fill_circle(Point::new(eye.x + 0.8, eye.y - 1.4 * k), 0.8, Color::white(0.95));
            }
        }
        let cheek = Rect::from_center(Point::new(face.x + side * 7.4, face.y + 4.6), 3.6, 2.2);
        ui.c.fill_rrect(cheek, 1.1, blush(tint).with_alpha(pose.cheeks));
    }
    // Siempre tiene la boca un poco abierta: es lo que hace un fantasma.
    let (w, h) = (2.6 + 1.6 * pose.mouth, 2.0 + 3.4 * pose.mouth);
    ui.c.fill_rrect(Rect::new(face.x - w / 2.0, face.y + 4.4, w, h), w.min(h) / 2.0, dark);
}
