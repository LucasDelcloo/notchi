//! La columna izquierda de los ajustes: grupos que se despliegan, con sus
//! secciones debajo. Aquí, dónde va cada fila, cómo se abre un grupo y por
//! dónde pasan las flechas; el dibujo es de la app.

use crate::geom::Rect;
use crate::settings_layout::{SIDEBAR_GAP, SIDEBAR_ITEM_H, SIDEBAR_TOP, SIDEBAR_W};

/// Alto de una sección dentro de su grupo (dp).
pub const CHILD_H: f32 = 30.0;
/// Lo que se mete hacia dentro.
pub const CHILD_X: f32 = 32.0;
/// Hueco bajo la última, y margen al final de la lista.
const CHILD_END: f32 = 4.0;
const BOTTOM: f32 = 12.0;
/// Lo que tarda un grupo en desplegarse, y en recogerse (s).
pub const OPEN_S: f64 = 0.18;
pub const CLOSE_S: f64 = 0.13;

/// Un grupo desplegado o recogido, o a medio camino.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fold {
    open: bool,
    from: f32,
    t0: f64,
}

impl Fold {
    /// Quieto.
    pub fn still(open: bool) -> Self {
        Self {
            open,
            from: open as u8 as f32,
            t0: f64::NEG_INFINITY,
        }
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Lo abre o lo cierra desde donde esté.
    pub fn set(&mut self, open: bool, now: f64) {
        if self.open != open {
            *self = Self {
                open,
                from: self.shown(now),
                t0: now,
            };
        }
    }

    /// Cuánto se ve: 0 recogido, 1 desplegado. Sale rápido y frena al llegar.
    pub fn shown(&self, now: f64) -> f32 {
        let to = self.open as u8 as f32;
        let left = 1.0 - ((now - self.t0) / self.secs()).clamp(0.0, 1.0) as f32;
        to + (self.from - to) * left * left * left
    }

    pub fn moving(&self, now: f64) -> bool {
        now - self.t0 < self.secs()
    }

    fn secs(&self) -> f64 {
        if self.open {
            OPEN_S
        } else {
            CLOSE_S
        }
    }
}

/// Una fila: la cabecera de un grupo (`child` None) o una de sus secciones.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Row {
    pub group: usize,
    pub child: Option<usize>,
    pub rect: Rect,
}

/// La lista colocada: sus filas, el hueco por el que asoman las secciones de
/// cada grupo y el alto de todo.
#[derive(Clone, Debug, PartialEq)]
pub struct Tree {
    pub rows: Vec<Row>,
    pub windows: Vec<Rect>,
    pub height: f32,
}

/// Coloca los grupos, de `counts` secciones cada uno, con lo que se ve de
/// ellos en `shown`. Un grupo de una sola sección es una fila sin más.
pub fn lay_out(counts: &[usize], shown: &[f32], scroll: f32) -> Tree {
    let mut y = SIDEBAR_TOP - scroll;
    let mut tree = Tree {
        rows: Vec::new(),
        windows: Vec::new(),
        height: 0.0,
    };
    for (group, &n) in counts.iter().enumerate() {
        let w = SIDEBAR_W - 24.0;
        tree.rows.push(Row {
            group,
            child: None,
            rect: Rect::new(12.0, y, w, SIDEBAR_ITEM_H),
        });
        y += SIDEBAR_ITEM_H + SIDEBAR_GAP;
        let full = if n > 1 {
            n as f32 * (CHILD_H + SIDEBAR_GAP) + CHILD_END
        } else {
            0.0
        };
        let h = full * shown.get(group).copied().unwrap_or(0.0);
        tree.windows.push(Rect::new(12.0, y, w, h));
        if h > 0.0 {
            tree.rows.extend((0..n).map(|i| Row {
                group,
                child: Some(i),
                rect: Rect::new(12.0 + CHILD_X, y + i as f32 * (CHILD_H + SIDEBAR_GAP), w - CHILD_X, CHILD_H),
            }));
        }
        y += h;
    }
    tree.height = y + scroll + BOTTOM;
    tree
}

impl Tree {
    /// La fila de la sección `at` (grupo y sección), o la de su grupo si está
    /// recogido.
    pub fn row_of(&self, at: (usize, usize)) -> Option<Rect> {
        let find = |child| self.rows.iter().find(|r| r.group == at.0 && r.child == child).map(|r| r.rect);
        find(Some(at.1)).or_else(|| find(None))
    }
}

/// La siguiente sección (o la anterior) por lo que se ve: un grupo recogido
/// cuenta como una fila. Tras la última, la primera.
pub fn step(counts: &[usize], open: &[bool], at: (usize, usize), down: bool) -> (usize, usize) {
    let mut stops = Vec::new();
    for (g, &n) in counts.iter().enumerate() {
        let n = if open.get(g).copied().unwrap_or(false) { n } else { 1 };
        stops.extend((0..n).map(|i| (g, i)));
    }
    let i = stops
        .iter()
        .position(|s| *s == at)
        .or_else(|| stops.iter().position(|s| s.0 == at.0))
        .unwrap_or(0);
    let n = stops.len().max(1);
    let j = if down { (i + 1) % n } else { (i + n - 1) % n };
    stops.get(j).copied().unwrap_or(at)
}

#[cfg(test)]
mod tests {
    use super::*;

    const COUNTS: [usize; 3] = [2, 3, 1];

    #[test]
    fn a_closed_group_is_one_row() {
        let t = lay_out(&COUNTS, &[0.0, 0.0, 0.0], 0.0);
        assert_eq!(t.rows.len(), 3);
        assert_eq!(t.rows[0].rect.y, SIDEBAR_TOP);
        assert_eq!(t.rows[1].rect.y - t.rows[0].rect.y, SIDEBAR_ITEM_H + SIDEBAR_GAP);
        // La sección de un grupo recogido se señala en el grupo.
        assert_eq!(t.row_of((1, 2)), Some(t.rows[1].rect));
    }

    #[test]
    fn opening_makes_room_and_never_overlaps() {
        let mut last = 0.0;
        for i in 0..=10 {
            let t = lay_out(&COUNTS, &[i as f32 / 10.0, 1.0, 1.0], 0.0);
            assert!(t.height >= last);
            last = t.height;
            let next = t.rows.iter().find(|r| (r.group, r.child) == (1, None)).unwrap();
            assert_eq!(next.rect.y, t.windows[0].bottom());
        }
        let t = lay_out(&COUNTS, &[1.0; 3], 0.0);
        for w in t.rows.windows(2) {
            assert!(w[1].rect.y >= w[0].rect.bottom(), "{w:?}");
        }
        assert_eq!(t.rows.len(), 3 + 2 + 3, "la única sección de un grupo es el grupo");
        assert!(t.row_of((1, 2)).unwrap().x > t.rows[0].rect.x);
    }

    #[test]
    fn scrolling_moves_rows_not_the_height() {
        let (a, b) = (lay_out(&COUNTS, &[1.0; 3], 0.0), lay_out(&COUNTS, &[1.0; 3], 25.0));
        assert_eq!(a.height, b.height);
        assert_eq!(a.rows[2].rect.y - 25.0, b.rows[2].rect.y);
    }

    #[test]
    fn arrows_walk_what_is_visible() {
        let open = [true, false, false];
        let mut at = (0, 0);
        let mut seen = vec![at];
        for _ in 0..4 {
            at = step(&COUNTS, &open, at, true);
            seen.push(at);
        }
        assert_eq!(seen, [(0, 0), (0, 1), (1, 0), (2, 0), (0, 0)]);
        assert_eq!(step(&COUNTS, &open, (0, 0), false), (2, 0));
        // Desde una sección de un grupo recogido, se sale del grupo.
        assert_eq!(step(&COUNTS, &open, (1, 2), true), (2, 0));
        assert_eq!(step(&COUNTS, &open, (1, 2), false), (0, 1));
    }

    #[test]
    fn a_group_turns_back_from_where_it_is() {
        let mut f = Fold::still(false);
        assert!(!f.moving(0.0));
        f.set(true, 10.0);
        assert_eq!(f.shown(10.0), 0.0);
        let half = f.shown(10.05);
        assert!(half > 0.5, "sale rápido: {half}");
        f.set(false, 10.05);
        assert!((f.shown(10.05) - half).abs() < 1e-6);
        assert_eq!(f.shown(10.05 + CLOSE_S), 0.0);
        assert!(!f.moving(10.05 + CLOSE_S) && !f.is_open());
    }
}
