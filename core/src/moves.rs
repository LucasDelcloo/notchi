//! La pausa para moverse: cuánto lleva el usuario sentado y cuándo
//! decírselo. Notchi no ve a nadie: solo sabe cuándo se usó por última vez el
//! ratón o el teclado, así que un rato sin tocarlos cuenta como pausa.

use crate::settings::MoveSettings;

/// Sin entrada durante tanto, ya se levantó: se vuelve a empezar.
pub const BREAK_S: f64 = 300.0;
/// Y con menos que esto sigue delante; entre medias, se espera a ver.
const THERE_S: f64 = 60.0;
/// Lo que propone, por turnos.
pub const TIPS: usize = 3;

/// Lo que se lleva sentado y el aviso que se ve.
#[derive(Clone, Copy, Debug, Default)]
pub struct Moves {
    since: Option<f64>,
    last: f64,
    shown_at: f64,
    shown: usize,
}

impl Moves {
    /// Cada minuto, con los segundos desde la última entrada. `true` si toca
    /// avisar; lo sigue siendo hasta que se avise o se haga una pausa.
    pub fn tick(&mut self, now: f64, idle_s: f64, cfg: &MoveSettings) -> bool {
        // El PC durmió, o estuvo apagado el ajuste: también es una pausa.
        let away = now - self.last >= BREAK_S;
        self.last = now;
        if !cfg.on || idle_s >= BREAK_S {
            self.since = None;
            return false;
        }
        if away {
            self.since = None;
        }
        let since = *self.since.get_or_insert(now - idle_s);
        idle_s < THERE_S && now - since >= cfg.every_min as f64 * 60.0
    }

    /// El aviso sale: se cuenta desde ahora, con otra propuesta.
    pub fn show(&mut self, now: f64) {
        self.since = Some(now);
        self.shown_at = now;
        self.shown += 1;
    }

    /// Cuál de las `TIPS` propuestas toca.
    pub fn tip(&self) -> usize {
        self.shown.saturating_sub(1) % TIPS
    }

    /// Lo que lleva a la vista el aviso.
    pub fn shown_for(&self, now: f64) -> f64 {
        (now - self.shown_at).max(0.0)
    }
}

/// Cómo se estira la mascota en el aviso: cuánto crece de alto, hacia dónde
/// se inclina (grados) y si cierra los ojos de gusto (0 a 1).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stretch {
    pub grow: f32,
    pub lean: f32,
    pub smile: f32,
}

/// Lo que dura el estirón entero; después se queda quieta.
pub const STRETCH_S: f64 = 4.4;

/// El estirón a los `t` segundos: se agacha, sube, se inclina a un lado y al
/// otro, y vuelve.
pub fn stretch(t: f64) -> Stretch {
    let t = t as f32;
    let ramp = |from: f32, secs: f32| {
        let x = ((t - from) / secs).clamp(0.0, 1.0);
        x * x * (3.0 - 2.0 * x)
    };
    let hold = |from: f32, up: f32, to: f32, down: f32| ramp(from, up) * (1.0 - ramp(to, down));
    Stretch {
        grow: 0.32 * hold(0.8, 0.45, 3.5, 0.4) - 0.14 * hold(0.45, 0.2, 0.75, 0.2) - 0.08 * hold(3.8, 0.12, 3.95, 0.35),
        lean: 14.0 * (hold(1.4, 0.4, 2.1, 0.5) - hold(2.3, 0.5, 3.1, 0.4)),
        smile: hold(0.8, 0.2, 60.0, 1.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ON: MoveSettings = MoveSettings { on: true, every_min: 45 };

    /// Un minuto tras otro, con `idle(m)` segundos sin entrada; los minutos
    /// en que avisó.
    fn run(minutes: u32, idle: impl Fn(u32) -> f64) -> Vec<u32> {
        let mut m = Moves::default();
        (0..minutes)
            .filter(|i| {
                let now = 1000.0 + *i as f64 * 60.0;
                let due = m.tick(now, idle(*i), &ON);
                if due {
                    m.show(now);
                }
                due
            })
            .collect()
    }

    #[test]
    fn once_every_so_often_while_working() {
        assert_eq!(run(140, |_| 2.0), [45, 90, 135]);
    }

    #[test]
    fn a_real_break_starts_over() {
        // A los 30 minutos se va seis.
        let idle = |i: u32| if (30..=36).contains(&i) { (i - 30) as f64 * 60.0 } else { 1.0 };
        assert_eq!(run(100, idle), [82]);
        // Cuatro no son una pausa.
        let idle = |i: u32| if (30..=34).contains(&i) { (i - 30) as f64 * 60.0 } else { 1.0 };
        assert_eq!(run(60, idle), [45]);
    }

    #[test]
    fn it_does_not_talk_to_an_empty_chair() {
        // Justo cuando tocaba no hay nadie; vuelve a los tres minutos.
        let idle = |i: u32| {
            if (43..=47).contains(&i) {
                30.0 + (i - 43) as f64 * 60.0
            } else {
                1.0
            }
        };
        assert_eq!(run(60, idle), [48]);
    }

    #[test]
    fn stays_due_until_shown() {
        let mut m = Moves::default();
        for i in 0..45 {
            assert!(!m.tick(i as f64 * 60.0, 0.0, &ON));
        }
        for i in 45..70 {
            assert!(m.tick(i as f64 * 60.0, 0.0, &ON), "{i}: esperaba a que acabara la concentración");
        }
    }

    #[test]
    fn sleep_and_switching_it_off_start_over() {
        let mut m = Moves::default();
        for i in 0..44 {
            m.tick(i as f64 * 60.0, 0.0, &ON);
        }
        let woke = 44.0 * 60.0 + 3600.0;
        assert!(!m.tick(woke, 0.0, &ON));
        assert!(!m.tick(woke + 60.0, 0.0, &ON));
        let off = MoveSettings { on: false, ..ON };
        let mut m = Moves::default();
        for i in 0..100 {
            assert!(!m.tick(i as f64 * 60.0, 0.0, &off));
        }
        assert!(!m.tick(6000.0, 0.0, &ON), "se cuenta desde que se enciende");
    }

    #[test]
    fn off_by_default_and_within_range() {
        use crate::settings::{Settings, MOVE_RANGE};
        let mut s = Settings::default();
        assert!(!s.moves.on);
        s.moves.every_min = 1;
        assert_eq!(s.clone().sanitized().moves.every_min, MOVE_RANGE.0);
        s.moves.every_min = 999;
        assert_eq!(s.sanitized().moves.every_min, MOVE_RANGE.1);
    }

    #[test]
    fn the_tips_take_turns() {
        let mut m = Moves::default();
        let seen: Vec<usize> = (0..4)
            .map(|i| {
                m.show(i as f64);
                m.tip()
            })
            .collect();
        assert_eq!(seen, [0, 1, 2, 0]);
        assert_eq!(m.shown_for(5.0), 2.0);
    }

    #[test]
    fn the_stretch_is_smooth_and_comes_back() {
        assert_eq!(stretch(0.0), Stretch::default());
        let end = stretch(STRETCH_S);
        assert!(end.grow.abs() < 1e-3 && end.lean.abs() < 1e-3 && end.smile == 1.0, "{end:?}");
        assert!(stretch(0.7).grow < -0.1, "se agacha antes");
        assert!(stretch(2.0).lean > 13.0 && stretch(2.95).lean < -13.0);
        for i in 0..600 {
            let (a, b) = (stretch(i as f64 / 120.0), stretch((i + 1) as f64 / 120.0));
            assert!((a.grow - b.grow).abs() < 0.03 && (a.lean - b.lean).abs() < 0.8, "{i}");
        }
    }
}
