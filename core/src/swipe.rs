//! Deslizar dos dedos a los lados en el panel táctil: una página por gesto.
//!
//! Windows manda el gesto como muchas muescas pequeñas de rueda horizontal, y
//! sigue mandándolas un rato por inercia después de levantar los dedos. Por
//! eso, tras cambiar de página, el resto del mismo gesto no cuenta.

/// Sin muescas durante este tiempo, el gesto terminó (segundos).
const GAP_S: f64 = 0.15;
/// Lo que hay que deslizar para cambiar de página, en muescas de rueda.
const NOTCHES: f32 = 1.0;

#[derive(Clone, Copy, Debug, Default)]
pub struct Swipe {
    acc: f32,
    last_t: f64,
    /// Este gesto ya cambió de página.
    spent: bool,
}

impl Swipe {
    /// Una muesca horizontal (`delta` > 0, hacia la derecha) en `now`. Devuelve
    /// si hay que avanzar (`true`) o retroceder (`false`) una página.
    pub fn step(&mut self, delta: f32, now: f64) -> Option<bool> {
        if delta == 0.0 {
            return None;
        }
        // Tras una pausa, o hacia el otro lado, es otro gesto.
        if now - self.last_t > GAP_S || delta.signum() != self.acc.signum() {
            self.acc = 0.0;
            self.spent = false;
        }
        self.last_t = now;
        self.acc += delta;
        if self.spent || self.acc.abs() < NOTCHES {
            return None;
        }
        self.spent = true;
        Some(self.acc > 0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Muescas de `delta` cada 10 ms desde `t0`: los cambios de página.
    fn swipe(s: &mut Swipe, delta: f32, n: usize, t0: f64) -> Vec<bool> {
        (0..n).filter_map(|i| s.step(delta, t0 + i as f64 * 0.01)).collect()
    }

    #[test]
    fn one_swipe_is_one_page_however_long_it_glides() {
        let mut s = Swipe::default();
        assert_eq!(swipe(&mut s, 0.2, 100, 10.0), [true]);
        assert_eq!(swipe(&mut s, 0.2, 100, 12.0), [true], "el siguiente gesto, otra");
    }

    #[test]
    fn the_side_decides_and_turning_back_counts_at_once() {
        let mut s = Swipe::default();
        assert_eq!(swipe(&mut s, -0.2, 20, 10.0), [false]);
        assert_eq!(swipe(&mut s, 0.2, 20, 10.2), [true]);
    }

    #[test]
    fn a_brush_or_a_sideways_drift_does_nothing() {
        let mut s = Swipe::default();
        assert!(swipe(&mut s, 0.1, 5, 10.0).is_empty());
        // Roces sueltos, separados: no se suman.
        for i in 0..20 {
            assert_eq!(s.step(0.4, 20.0 + i as f64), None);
        }
        assert_eq!(s.step(0.0, 50.0), None);
    }

    #[test]
    fn a_tilting_wheel_moves_one_page_per_tilt() {
        let mut s = Swipe::default();
        assert_eq!(s.step(1.0, 10.0), Some(true));
        assert_eq!(s.step(1.0, 11.0), Some(true));
    }
}
