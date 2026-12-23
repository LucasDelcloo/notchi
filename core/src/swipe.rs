//! Deslizar dos dedos a los lados en el panel táctil: una página por gesto.
//!
//! Windows manda el gesto como muchas muescas pequeñas de rueda horizontal, y
//! sigue mandándolas un rato por inercia después de levantar los dedos. Por
//! eso, tras cambiar de página, el resto del mismo gesto no cuenta.
//!
//! Un gesto torcido manda muescas de los dos ejes: es del que antes llega a
//! una entera. Así una diagonal no pasa dos páginas, ni una lista larga que se
//! desplaza un poco de lado cambia de página.

/// Sin muescas durante este tiempo, el gesto terminó (segundos).
const GAP_S: f64 = 0.15;
/// Lo que hay que deslizar para cambiar de página, en muescas de rueda.
const NOTCHES: f32 = 1.0;

#[derive(Clone, Copy, Debug, Default)]
pub struct Swipe {
    acc: f32,
    /// Lo que el gesto lleva hacia arriba o abajo, sin signo.
    across: f32,
    last_t: f64,
    /// Este gesto ya cambió de página.
    spent: bool,
    /// Este gesto es vertical: lo que se tuerza a los lados no cuenta.
    vertical: bool,
}

impl Swipe {
    /// Una muesca horizontal (`delta` > 0, hacia la derecha) en `now`. Devuelve
    /// si hay que avanzar (`true`) o retroceder (`false`) una página.
    pub fn step(&mut self, delta: f32, now: f64) -> Option<bool> {
        if delta == 0.0 {
            return None;
        }
        self.after_a_pause(now);
        // Hacia el otro lado también es otro gesto, si este no era vertical.
        if delta.signum() != self.acc.signum() {
            self.acc = 0.0;
            if !self.vertical {
                self.across = 0.0;
                self.spent = false;
            }
        }
        self.acc += delta;
        if self.spent || self.vertical || self.acc.abs() < NOTCHES {
            return None;
        }
        self.spent = true;
        Some(self.acc > 0.0)
    }

    /// Una muesca vertical en `now`. Devuelve si cuenta: en un gesto que ya
    /// cambió de página hacia un lado, no.
    pub fn step_vertical(&mut self, delta: f32, now: f64) -> bool {
        self.after_a_pause(now);
        self.across += delta.abs();
        if !self.spent && self.across >= NOTCHES {
            self.vertical = true;
        }
        !self.spent
    }

    /// Tras una pausa empieza otro gesto.
    fn after_a_pause(&mut self, now: f64) {
        if now - self.last_t > GAP_S {
            *self = Self::default();
        }
        self.last_t = now;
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

    /// Un gesto torcido: cada 10 ms, `h` a los lados y `v` en vertical.
    fn bent(s: &mut Swipe, h: f32, v: f32, n: usize, t0: f64) -> Vec<bool> {
        (0..n)
            .filter_map(|i| {
                let t = t0 + i as f64 * 0.01;
                s.step_vertical(v, t);
                s.step(h, t)
            })
            .collect()
    }

    #[test]
    fn a_bent_gesture_belongs_to_the_axis_that_gets_there_first() {
        let mut s = Swipe::default();
        assert!(bent(&mut s, 0.1, 0.2, 100, 10.0).is_empty(), "más vertical");
        assert_eq!(bent(&mut s, 0.2, 0.1, 100, 12.0), [true], "más a los lados");
        assert!(!s.step_vertical(0.1, 13.0), "y lo que se tuerza ya no cuenta");
        assert!(s.step_vertical(0.1, 14.0), "en otro gesto, sí");
        assert_eq!(bent(&mut s, 0.2, 0.0, 20, 16.0), [true]);
        assert_eq!(swipe(&mut s, -0.2, 20, 16.2), [false], "y la vuelta cuenta");
    }

    #[test]
    fn scrolling_a_long_list_never_changes_page() {
        let mut s = Swipe::default();
        for i in 0..400 {
            let t = 10.0 + i as f64 * 0.01;
            s.step_vertical(-0.3, t);
            // El dedo se va un poco a un lado y luego al otro.
            assert_eq!(s.step(if (i / 50) % 2 == 0 { 0.05 } else { -0.05 }, t), None);
        }
        assert_eq!(swipe(&mut s, 0.2, 20, 15.0), [true], "tras la pausa, sí");
    }

    #[test]
    fn a_tilting_wheel_moves_one_page_per_tilt() {
        let mut s = Swipe::default();
        assert_eq!(s.step(1.0, 10.0), Some(true));
        assert_eq!(s.step(1.0, 11.0), Some(true));
    }
}
