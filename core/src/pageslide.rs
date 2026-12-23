//! El deslizamiento entre páginas del notch abierto (#3): la nueva entra por
//! un lado y la vieja sale por el otro, las dos a la vez.

/// Lo que dura un cambio de página.
pub const SLIDE_S: f64 = 0.28;

/// Un cambio de página en marcha. Las posiciones van en anchos de página:
/// 0 es su sitio, 1 una página a la derecha y -1 una a la izquierda.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PageSlide {
    /// 1 si la nueva entra por la derecha, -1 si entra por la izquierda.
    dir: f32,
    t0: f64,
    /// Dónde estaba la página nueva al empezar.
    from: f32,
}

impl PageSlide {
    /// Empieza en `now`. Si `running` seguía en marcha, sale de donde estaba:
    /// la página que se va es la que aún estaba entrando, y no salta.
    pub fn start(forward: bool, now: f64, running: Option<&PageSlide>) -> Self {
        let dir = if forward { 1.0 } else { -1.0 };
        Self {
            dir,
            t0: now,
            from: dir + running.map_or(0.0, |s| s.incoming(now)),
        }
    }

    /// Dónde está la página que entra.
    pub fn incoming(&self, now: f64) -> f32 {
        let left = 1.0 - ((now - self.t0) / SLIDE_S).clamp(0.0, 1.0) as f32;
        // Sale rápido y frena al llegar.
        self.from * left * left * left
    }

    /// Dónde está la página que se va: pegada a la otra.
    pub fn outgoing(&self, now: f64) -> f32 {
        self.incoming(now) - self.dir
    }

    pub fn done(&self, now: f64) -> bool {
        now - self.t0 >= SLIDE_S
    }
}

/// Si ir de la página `from` a la `to`, de `n` en fila, es avanzar. Con más de
/// dos, de la última a la primera también avanza, y al revés retrocede: la
/// rueda da la vuelta.
pub fn is_forward(from: usize, to: usize, n: usize) -> bool {
    if n > 2 && from + 1 == n && to == 0 {
        true
    } else if n > 2 && from == 0 && to + 1 == n {
        false
    } else {
        to > from
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_new_page_arrives_and_the_old_one_leaves() {
        for (forward, side) in [(true, 1.0), (false, -1.0)] {
            let s = PageSlide::start(forward, 5.0, None);
            assert_eq!((s.incoming(5.0), s.outgoing(5.0)), (side, 0.0));
            assert_eq!((s.incoming(5.0 + SLIDE_S), s.outgoing(5.0 + SLIDE_S)), (0.0, -side));
            assert!(!s.done(5.0 + SLIDE_S / 2.0) && s.done(5.0 + SLIDE_S));
        }
    }

    #[test]
    fn it_only_moves_one_way_and_slows_down() {
        let s = PageSlide::start(true, 0.0, None);
        let at: Vec<f32> = (0..=20).map(|i| s.incoming(SLIDE_S * i as f64 / 20.0)).collect();
        assert!(at.windows(2).all(|w| w[1] < w[0]), "{at:?}");
        assert!(at[0] - at[1] > 5.0 * (at[18] - at[19]), "{at:?}");
    }

    #[test]
    fn a_change_halfway_does_not_jump() {
        let first = PageSlide::start(true, 0.0, None);
        let now = SLIDE_S / 3.0;
        for forward in [true, false] {
            let next = PageSlide::start(forward, now, Some(&first));
            assert!((next.outgoing(now) - first.incoming(now)).abs() < 1e-6);
        }
        // Volver a la de antes: sigue desde donde se la estaba viendo.
        let back = PageSlide::start(false, now, Some(&first));
        assert!((back.incoming(now) - first.outgoing(now)).abs() < 1e-6);
    }

    #[test]
    fn the_direction_follows_the_order_and_wraps() {
        assert!(is_forward(0, 1, 5) && is_forward(1, 3, 5));
        assert!(!is_forward(1, 0, 5) && !is_forward(4, 2, 5));
        assert!(is_forward(4, 0, 5), "de la última a la primera");
        assert!(!is_forward(0, 4, 5), "de la primera a la última");
        assert!(is_forward(0, 1, 2) && !is_forward(1, 0, 2));
    }
}
