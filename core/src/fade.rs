//! Transiciones cortas de la interfaz: el resalte de un botón, la bola de un
//! interruptor. Salen rápido y frenan al llegar, y si el destino cambia a
//! medio camino siguen desde donde están.

/// Lo que tarda el resalte bajo el puntero en aparecer o irse (s).
pub const HOVER_S: f64 = 0.12;
/// Lo que tarda un botón en hundirse, y en volver al soltarlo (s).
pub const PRESS_S: f64 = 0.10;
pub const RELEASE_S: f64 = 0.16;
/// Lo que tarda la bola de un interruptor en cruzar (s).
pub const SWITCH_S: f64 = 0.16;

/// Un valor que va de `from` a `to`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fade {
    from: f32,
    to: f32,
    t0: f64,
    secs: f64,
}

impl Fade {
    /// Quieto en `v`.
    pub fn still(v: f32) -> Self {
        Self {
            from: v,
            to: v,
            t0: 0.0,
            secs: 0.0,
        }
    }

    /// Hacia `to` en `secs`, desde donde esté en `now`. Repetir el mismo
    /// destino no lo reinicia.
    pub fn aim(&mut self, to: f32, secs: f64, now: f64) {
        if self.to != to {
            *self = Self {
                from: self.at(now),
                to,
                t0: now,
                secs,
            };
        }
    }

    pub fn at(&self, now: f64) -> f32 {
        if self.done(now) {
            return self.to;
        }
        let left = 1.0 - ((now - self.t0) / self.secs).clamp(0.0, 1.0) as f32;
        self.to + (self.from - self.to) * left * left * left
    }

    pub fn done(&self, now: f64) -> bool {
        self.from == self.to || now - self.t0 >= self.secs
    }
}

/// Las transiciones en marcha de una ventana, por clave (el id del control).
/// Solo guarda lo que no está en reposo: con el ratón fuera, está vacía.
#[derive(Debug, Default)]
pub struct Fades {
    items: Vec<(u64, Fade, bool)>,
}

impl Fades {
    /// Lleva `key` hacia `to` en `secs` y devuelve dónde está y si sigue en
    /// marcha. `rest` es donde está lo que no se ha movido.
    pub fn toward(&mut self, key: u64, rest: f32, to: f32, secs: f64, now: f64) -> (f32, bool) {
        let i = match self.items.iter().position(|(k, ..)| *k == key) {
            Some(i) => i,
            None if to == rest => return (rest, false),
            None => {
                self.items.push((key, Fade::still(rest), true));
                self.items.len() - 1
            }
        };
        let (_, fade, seen) = &mut self.items[i];
        *seen = true;
        fade.aim(to, secs, now);
        let (value, moving) = (fade.at(now), !fade.done(now));
        if !moving && to == rest {
            self.items.swap_remove(i);
        }
        (value, moving)
    }

    /// `key` está en `v` ahora mismo, sin camino (un toque tan corto que no
    /// llegó a verse pulsado).
    pub fn put(&mut self, key: u64, v: f32) {
        self.items.retain(|(k, ..)| *k != key);
        self.items.push((key, Fade::still(v), true));
    }

    /// Al acabar el fotograma: lo que no se dibujó en él se olvida.
    pub fn end_frame(&mut self) {
        self.items.retain_mut(|(_, _, seen)| std::mem::take(seen));
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_fast_and_lands_exactly() {
        let mut f = Fade::still(0.0);
        f.aim(1.0, 0.5, 5.0);
        assert_eq!(f.at(5.0), 0.0);
        assert!(f.at(5.25) > 0.8, "a mitad de tiempo ya casi ha llegado");
        assert!(!f.done(5.25));
        assert_eq!(f.at(5.5), 1.0);
        assert!(f.done(5.5));
    }

    #[test]
    fn turning_back_does_not_jump() {
        let mut f = Fade::still(0.0);
        f.aim(1.0, 0.1, 0.0);
        let mid = f.at(0.03);
        f.aim(0.0, 0.1, 0.03);
        assert_eq!(f.at(0.03), mid);
        assert!(f.at(0.05) < mid);
        assert_eq!(f.at(0.13), 0.0);
    }

    #[test]
    fn asking_for_the_same_again_does_not_start_over() {
        let mut f = Fade::still(0.0);
        f.aim(1.0, 0.1, 0.0);
        f.aim(1.0, 0.1, 0.09);
        assert!(f.done(0.1));
    }

    /// El reloj de fotogramas se para cuando nada pide seguir: algo que nunca
    /// acaba tendría al notch dibujando sin fin.
    #[test]
    fn everything_comes_to_rest_and_is_forgotten() {
        let mut all = Fades::default();
        assert_eq!(all.toward(7, 0.0, 0.0, HOVER_S, 1.0), (0.0, false));
        assert!(all.is_empty(), "lo que está en reposo no ocupa");
        assert!(all.toward(7, 0.0, 1.0, HOVER_S, 1.0).1);
        all.end_frame();
        assert_eq!(all.toward(7, 0.0, 1.0, HOVER_S, 2.0), (1.0, false));
        all.end_frame();
        assert!(all.toward(7, 0.0, 0.0, HOVER_S, 3.0).1);
        all.end_frame();
        assert_eq!(all.toward(7, 0.0, 0.0, HOVER_S, 4.0), (0.0, false));
        assert!(all.is_empty());
    }

    #[test]
    fn what_is_no_longer_drawn_is_forgotten() {
        let mut all = Fades::default();
        all.toward(7, 0.0, 1.0, HOVER_S, 1.0);
        all.end_frame();
        all.end_frame();
        assert!(all.is_empty());
    }

    /// El ratón vuelve tras un rato sin fotogramas: empieza desde el principio.
    #[test]
    fn a_long_pause_does_not_skip_the_start() {
        let mut all = Fades::default();
        all.toward(7, 0.0, 1.0, HOVER_S, 1.0);
        all.toward(7, 0.0, 1.0, HOVER_S, 2.0);
        assert_eq!(all.toward(7, 0.0, 0.0, HOVER_S, 90.0).0, 1.0);
    }

    /// Un interruptor: al pulsarlo sale de donde estaba, y en el fotograma
    /// siguiente el valor nuevo ya es el suyo.
    #[test]
    fn a_switch_crosses_and_stays() {
        let mut all = Fades::default();
        assert_eq!(all.toward(7, 0.0, 1.0, SWITCH_S, 1.0), (0.0, true));
        all.end_frame();
        let (mid, moving) = all.toward(7, 1.0, 1.0, SWITCH_S, 1.05);
        assert!(moving && mid > 0.0 && mid < 1.0);
        all.end_frame();
        assert_eq!(all.toward(7, 1.0, 1.0, SWITCH_S, 2.0), (1.0, false));
        assert!(all.is_empty());
    }

    #[test]
    fn a_quick_tap_is_seen() {
        let mut all = Fades::default();
        all.put(7, 1.0);
        let (v, moving) = all.toward(7, 0.0, 0.0, RELEASE_S, 1.0);
        assert!(moving && v == 1.0);
        assert_eq!(all.toward(7, 0.0, 0.0, RELEASE_S, 2.0), (0.0, false));
    }
}
