//! El aviso de un ayudante de IA cuando lo da su mascota: ella, su nombre y lo
//! que pasó; debajo, qué ayudante es y en qué carpeta.

use crate::activities::system_peek_text;
use crate::gfx::{TextStyle, Weight};
use crate::icons::Icon;
use crate::state::{AppState, PeekKind};
use crate::ui::Ui;
use notchi_core::agent::{Notice, NoticeKind};
use notchi_core::agent_hooks::Helper;
use notchi_core::geom::{palette, Color, Point, Rect};
use notchi_core::mascot::Pose;
use notchi_core::settings::{MascotLook, Settings};

/// La que da el aviso: la suya, o la de todo si tiene nombre. `None`, el
/// aviso de siempre.
fn teller(s: &Settings, n: &Notice) -> Option<MascotLook> {
    if !s.mascot || matches!(n.kind, NoticeKind::NotFound | NoticeKind::Unreadable) {
        return None;
    }
    let who = Helper::of(&n.who);
    let look = s.mascot_look(who);
    let own = who.is_some_and(|h| s.agent_mascots.get(h).is_some());
    (own || !look.name.trim().is_empty()).then_some(look)
}

/// Lo que dice: con nombre, es ella quien acabó, y debajo se dice de quién es.
fn told(n: &Notice, name: &str) -> (String, String) {
    let name = name.trim();
    if name.is_empty() {
        return system_peek_text(&PeekKind::Agent(n.clone()));
    }
    let folder = match n.folder.as_str() {
        "" => n.who.clone(),
        f => format!("{} · {f}", n.who),
    };
    system_peek_text(&PeekKind::Agent(Notice {
        who: name.to_string(),
        folder,
        kind: n.kind,
    }))
}

/// Dibuja el aviso sobre el cuerpo de 310×60. `false` si no hay mascota que
/// lo dé.
pub fn draw(ui: &mut Ui, st: &AppState, body: Rect, n: &Notice) -> bool {
    let Some(look) = teller(&st.settings, n) else {
        return false;
    };
    let awake = Pose::awake();
    let (pose, icon, color) = match n.kind {
        NoticeKind::Done(_) => (Pose::happy(), Icon::CheckCircle, palette::GREEN),
        NoticeKind::Wait => (Pose { wide: 0.6, ..awake }, Icon::Bell, palette::ORANGE),
        _ => (Pose { brow: 1.0, ..awake }, Icon::Info, palette::RED),
    };
    let cy = body.y + 30.0;
    let face = Rect::from_center(Point::new(body.x + 42.0, cy), 60.0, 30.0);
    crate::mascot::draw_look(ui, face, pose, look.kind, look.tint);
    ui.c.icon(icon, Rect::from_center(Point::new(body.right() - 26.0, cy), 18.0, 18.0), color);
    let (title, sub) = told(n, &look.name);
    let line = |y: f32, h: f32| Rect::new(body.x + 80.0, body.y + y, body.w - 80.0 - 44.0, h);
    let st = TextStyle::new(13.0).weight(Weight::Semibold).color(Color::white(0.96));
    ui.c.text(&title, line(14.0, 18.0), &st);
    ui.c.text(&sub, line(32.0, 14.0), &TextStyle::new(11.5).color(palette::TEXT_DIM));
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use notchi_core::settings::MascotKind;

    fn notice(folder: &str, kind: NoticeKind) -> Notice {
        Notice {
            who: "Claude".into(),
            folder: folder.into(),
            kind,
        }
    }

    #[test]
    fn a_named_mascot_tells_it_and_says_whose_it_is() {
        let (title, sub) = told(&notice("notes", NoticeKind::Done(Some(65))), " Clem ");
        assert!(title.starts_with("Clem "), "{title}");
        assert_eq!(sub, "Claude · notes · 1 min");
        assert_eq!(told(&notice("", NoticeKind::Wait), "Clem").1, "Claude");
        assert!(told(&notice("notes", NoticeKind::Wait), " ").0.starts_with("Claude "));
    }

    #[test]
    fn without_a_mascot_of_its_own_or_a_name_the_notice_stays_as_it_was() {
        let n = notice("notes", NoticeKind::Wait);
        let mut s = Settings::default();
        assert_eq!(teller(&s, &n), None);
        s.mascot_name = "Pip".into();
        assert_eq!(teller(&s, &n).unwrap().name, "Pip");
        s.agent_mascots.turn(Helper::Claude, true, MascotKind::Buh);
        assert_eq!(teller(&s, &n).unwrap().kind, MascotKind::Buh);
        assert_eq!(teller(&s, &notice("", NoticeKind::NotFound)), None);
        s.mascot = false;
        assert_eq!(teller(&s, &n), None);
    }
}
