//! Dibuja las mascotas de los ayudantes de IA que trabajan a la vez, en fila
//! sobre el notch cerrado.

use crate::clock;
use crate::gfx::{TextStyle, Weight};
use crate::mascot::draw_look;
use crate::state::AppState;
use crate::ui::Ui;
use notchi_core::crowd::MORE_W;
use notchi_core::geom::{Color, Rect};
use notchi_core::visit::STAY_FPS;

pub fn draw(ui: &mut Ui, st: &AppState, body: Rect) {
    let now = clock::mono();
    let mut calm = !st.crowd.sliding(now);
    for (x, visit) in st.crowd.seats(now) {
        let pose = visit.pose(now, (0.0, 0.0));
        calm &= visit.stays() && pose.hidden == 0.0;
        let look = st.settings.mascot_look(visit.who);
        draw_look(ui, body.offset(x, 0.0), pose, look.kind, look.tint);
    }
    if st.crowd.more() > 0 {
        let at = Rect::new(body.right() - MORE_W - 10.0, body.y, MORE_W, body.h);
        let style = TextStyle::new(12.0).weight(Weight::Semibold).color(Color::white(0.6)).center();
        ui.c.text(&format!("+{}", st.crowd.more()), at, &style);
    }
    if calm {
        ui.request_live_fps(STAY_FPS);
    } else {
        ui.request_live();
    }
}
