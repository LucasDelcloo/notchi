//! Cambiar el orden de una lista arrastrando sus filas. Las posiciones van en
//! puestos (0 es la primera fila), así el desplazamiento del panel no cuenta.

use crate::fade::Fade;

/// Lo que tarda una fila en hacer sitio, o en caer en el suyo (s).
pub const MOVE_S: f64 = 0.18;
/// Cuánto hay que mover el puntero para que sea arrastrar y no un clic.
pub const LIFT: f32 = 0.08;

#[derive(Clone, Copy, Debug)]
struct Held {
    item: u8,
    from: usize,
    /// Dónde se pulsó, y dónde está ahora la fila.
    pressed: f32,
    top: f32,
    lifted: bool,
}

/// La fila que se arrastra y dónde está cada una mientras se mueven.
#[derive(Debug, Default)]
pub struct Reorder {
    held: Option<Held>,
    rows: Vec<(u8, Fade)>,
}

impl Reorder {
    /// La fila `item`, del puesto `from` de `count`, sigue pulsada con el
    /// puntero en `pointer`.
    pub fn hold(&mut self, item: u8, from: usize, count: usize, pointer: f32) {
        let h = self.held.get_or_insert(Held {
            item,
            from,
            pressed: pointer,
            top: from as f32,
            lifted: false,
        });
        let by = pointer - h.pressed;
        h.lifted |= by.abs() > LIFT;
        if h.lifted {
            h.top = (h.from as f32 + by).clamp(0.0, count.saturating_sub(1) as f32);
        }
    }

    /// La fila levantada, si la hay.
    pub fn lifted(&self) -> Option<u8> {
        self.held.filter(|h| h.lifted).map(|h| h.item)
    }

    /// Se soltó: de qué puesto a cuál, si cambió.
    pub fn drop_row(&mut self) -> Option<(usize, usize)> {
        let h = self.held.take().filter(|h| h.lifted)?;
        let to = h.top.round() as usize;
        (to != h.from).then_some((h.from, to))
    }

    /// Se dejó a medias: todo vuelve a su sitio.
    pub fn cancel(&mut self) {
        self.held = None;
    }

    /// Dónde se dibuja `item`, cuyo puesto es `slot`, y si sigue moviéndose.
    pub fn place(&mut self, item: u8, slot: usize, now: f64) -> (f32, bool) {
        let i = self.rows.iter().position(|(k, _)| *k == item).unwrap_or_else(|| {
            self.rows.push((item, Fade::still(slot as f32)));
            self.rows.len() - 1
        });
        let fade = &mut self.rows[i].1;
        let held = self.held.filter(|h| h.lifted);
        if let Some(h) = held.filter(|h| h.item == item) {
            *fade = Fade::still(h.top);
            return (h.top, false);
        }
        let slot = held.map_or(slot, |h| make_room(h.from, h.top.round() as usize, slot));
        fade.aim(slot as f32, MOVE_S, now);
        (fade.at(now), !fade.done(now))
    }
}

/// El puesto de la fila de `slot` si la de `from` pasa a `to`.
fn make_room(from: usize, to: usize, slot: usize) -> usize {
    if slot > from && slot <= to {
        slot - 1
    } else if slot < from && slot >= to {
        slot + 1
    } else {
        slot
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_click_does_not_move_anything() {
        let mut r = Reorder::default();
        r.hold(3, 1, 5, 1.5);
        r.hold(3, 1, 5, 1.55);
        assert_eq!(r.lifted(), None);
        assert_eq!(r.drop_row(), None);
    }

    #[test]
    fn the_others_make_room_and_the_row_lands_where_it_is_dropped() {
        let mut r = Reorder::default();
        for slot in 0..4 {
            assert_eq!(r.place(slot as u8, slot, 0.0), (slot as f32, false));
        }
        r.hold(0, 0, 4, 0.5);
        r.hold(0, 0, 4, 2.6);
        assert_eq!(r.lifted(), Some(0));
        assert!((r.place(0, 0, 1.0).0 - 2.1).abs() < 1e-4, "va con el puntero");
        assert!(r.place(1, 1, 1.0).1);
        r.place(2, 2, 1.0);
        r.place(3, 3, 1.0);
        let at: Vec<f32> = (1..4).map(|s| r.place(s as u8, s, 2.0).0).collect();
        assert_eq!(at, [0.0, 1.0, 3.0]);
        assert_eq!(r.drop_row(), Some((0, 2)));
        // Ya en su puesto nuevo, cae desde donde se soltó.
        let (y, moving) = r.place(0, 2, 2.0);
        assert!(moving && (y - 2.1).abs() < 1e-4);
        assert_eq!(r.place(1, 0, 2.0), (0.0, false), "las demás ya estaban");
        assert_eq!(r.place(0, 2, 3.0), (2.0, false));
    }

    #[test]
    fn it_does_not_leave_the_list() {
        let mut r = Reorder::default();
        r.hold(1, 1, 3, 1.5);
        r.hold(1, 1, 3, 90.0);
        assert_eq!(r.drop_row(), Some((1, 2)));
        r.hold(1, 1, 3, 1.5);
        r.hold(1, 1, 3, -90.0);
        assert_eq!(r.drop_row(), Some((1, 0)));
    }

    #[test]
    fn cancelling_puts_everything_back() {
        let mut r = Reorder::default();
        r.place(0, 0, 0.0);
        r.hold(0, 0, 3, 0.5);
        r.hold(0, 0, 3, 2.5);
        r.place(0, 0, 1.0);
        r.cancel();
        assert_eq!(r.drop_row(), None);
        assert!(r.place(0, 0, 1.0).1);
        assert_eq!(r.place(0, 0, 2.0), (0.0, false));
    }
}
