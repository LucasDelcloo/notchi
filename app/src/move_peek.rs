//! El aviso de moverse un poco (`notchi_core::moves`), sobre el cuerpo de
//! 310×60: la mascota se estira para que se la imite, y una propuesta corta.

use crate::clock;
use crate::commands::Command;
use crate::gfx::{TextStyle, Weight};
use crate::icons::Icon;
use crate::mascot::draw_mascot;
use crate::state::AppState;
use crate::ui::{wid, PillStyle, Ui};
use notchi_core::geom::{palette, Point, Rect};
use notchi_core::i18n::Text;
use notchi_core::mascot::{Mascot, Pose, SLEEP_AFTER_S};
use notchi_core::moves::{stretch, STRETCH_S, TIPS};
use windows::Foundation::Numerics::Matrix3x2;

const TITLE: Text = Text::new("Hora de moverse", "Time to move");
const SUBS: [Text; TIPS] = [
    Text::new("Espalda recta, hombros sueltos", "Sit up, shoulders loose"),
    Text::new("De pie un minuto, y a estirarse", "Stand up and have a stretch"),
    Text::new("Un paseo hasta la ventana", "Walk to the window and back"),
];
const OK: Text = Text::new("Vale", "OK");
/// El centro de la cara, y cuánto baja su barbilla: se estira desde ahí.
const FACE: Point = Point::new(42.0, 31.0);
const CHIN: f32 = 10.0;

pub fn draw(ui: &mut Ui, st: &mut AppState, body: Rect) {
    let at = |x: f32, y: f32, w: f32, h: f32| Rect::new(body.x + x, body.y + y, w, h);
    let face = Point::new(body.x + FACE.x, body.y + FACE.y);
    if st.settings.mascot {
        let t = st.moves.shown_for(clock::mono());
        draw_stretching(ui, face, t);
        if t < STRETCH_S {
            ui.request_live();
        }
    } else {
        ui.c.icon(Icon::Coffee, Rect::from_center(face, 22.0, 22.0), palette::TEXT);
    }
    ui.c.text(&TITLE, at(80.0, 14.0, 160.0, 18.0), &TextStyle::new(13.0).weight(Weight::Semibold));
    let sub = TextStyle::new(11.5).color(palette::TEXT_DIM);
    ui.c.text(&SUBS[st.moves.tip()], at(80.0, 32.0, 168.0, 14.0), &sub);
    let ok = ui.pill(wid("peek.move_ok"), at(252.0, 19.0, 46.0, 22.0), &OK, None, PillStyle::Neutral);
    if ok.clicked {
        st.cmds.push(Command::DismissPeek);
    }
}

fn draw_stretching(ui: &mut Ui, face: Point, t: f64) {
    let s = stretch(t);
    let prev = ui.c.save_transform();
    let (sin, cos) = s.lean.to_radians().sin_cos();
    let (sx, sy) = (1.0 - 0.45 * s.grow, 1.0 + s.grow);
    let base = Point::new(face.x, face.y + CHIN);
    let lean = Matrix3x2 {
        M11: sx * cos,
        M12: sx * sin,
        M21: -sy * sin,
        M22: sy * cos,
        M31: base.x - base.x * sx * cos + base.y * sy * sin,
        M32: base.y - base.x * sx * sin - base.y * sy * cos,
    };
    ui.c.restore_transform(lean * prev);
    let pose = Pose {
        smile: s.smile,
        // Recién llegada: despierta y mirando al frente.
        ..Mascot::new(0.0, 1, SLEEP_AFTER_S).pose(1.0)
    };
    draw_mascot(ui, Rect::from_center(face, 60.0, 30.0), pose);
    ui.c.restore_transform(prev);
}
