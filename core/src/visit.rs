//! Las visitas de la mascota: un par de segundos en el notch cuando pasa algo
//! (beber, acabar una concentración, poca batería) o cuando se la acaricia.
//! Cada una es una función pura del tiempo y se acaba sola: entre visitas no
//! hay nada que mover ni temporizador en marcha.

use crate::mascot::{Extra, Pose};
use crate::settings::MascotMood;

/// Lo que espera una visita a que el notch quede libre (s).
pub const WAIT_S: f64 = 15.0;
/// Con el puntero encima, lo que se queda como mucho: quien va al notch
/// quiere abrirlo.
pub const HOVER_S: f64 = 0.9;
/// La música no la trae más de una vez en este tiempo.
pub const MUSIC_GAP_S: f64 = 600.0;
/// Caricias seguidas que la marean, y en cuánto tiempo.
const DIZZY_PETS: usize = 4;
const PETS_S: f64 = 2.5;

/// Por qué viene.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Moment {
    /// Un trago de agua.
    Sip,
    /// Acabó una concentración, o se llegó al objetivo de agua.
    Proud,
    /// Queda poca batería.
    Worried,
    /// Y llegó el cargador.
    Relieved,
    /// Empezó una canción.
    Music,
    /// Tras saludar, se queda mirando el puntero.
    Curious,
    /// Una caricia (un clic), y demasiadas.
    Petted,
    Dizzy,
}

impl Moment {
    pub const ALL: [Moment; 8] = [
        Moment::Sip,
        Moment::Proud,
        Moment::Worried,
        Moment::Relieved,
        Moment::Music,
        Moment::Curious,
        Moment::Petted,
        Moment::Dizzy,
    ];

    pub fn secs(self) -> f64 {
        match self {
            Moment::Sip => 2.2,
            Moment::Proud => 2.4,
            Moment::Worried => 2.6,
            Moment::Relieved => 1.8,
            Moment::Music => 3.0,
            Moment::Curious => 2.5,
            Moment::Petted => 1.4,
            Moment::Dizzy => 1.8,
        }
    }

    fn wanted(self, mood: MascotMood) -> bool {
        match mood {
            MascotMood::Quiet => false,
            MascotMood::Normal => self != Moment::Music,
            MascotMood::Playful => true,
        }
    }

    /// La pose a los `t` segundos. `look` es hacia dónde queda el puntero.
    fn pose(self, t: f64, look: (f32, f32)) -> Pose {
        let p = (t / self.secs()).clamp(0.0, 1.0) as f32;
        let t = t as f32;
        // Un salto cada `every` segundos, cada vez más bajo.
        let hop = |every: f32, high: f32| -(std::f32::consts::PI * t / every).sin().abs() * high * (1.0 - p);
        let happy = Pose {
            smile: 1.0,
            cheeks: 0.9,
            ..Pose::awake()
        };
        match self {
            // La gota llega, la mascota abre la boca y sonríe.
            Moment::Sip if p < 0.45 => Pose {
                mouth: smooth((p - 0.15) / 0.2),
                extra: Some((Extra::Drop, p / 0.45)),
                ..Pose::awake()
            },
            Moment::Sip => happy,
            Moment::Proud => Pose {
                bob: hop(0.4, 4.0),
                extra: Some((Extra::Star, p)),
                ..happy
            },
            Moment::Worried => Pose {
                brow: smooth(p / 0.12),
                look: 0.8 * (t * 2.4).sin(),
                extra: Some((Extra::Sweat, (t / 1.3).fract())),
                cheeks: 0.4,
                ..Pose::awake()
            },
            Moment::Relieved => Pose {
                extra: Some((Extra::Bolt, p)),
                ..happy
            },
            Moment::Music => Pose {
                bob: 1.4 * (t * 9.0).sin(),
                sway: 1.8 * (t * 4.5).sin(),
                extra: Some((Extra::Note, (t / 1.5).fract())),
                ..happy
            },
            Moment::Curious => Pose {
                open: blink(t - 1.3),
                look: look.0,
                look_y: look.1,
                ..Pose::awake()
            },
            Moment::Petted => Pose {
                cheeks: 1.0,
                bob: 0.8 * smooth(p / 0.1) * (1.0 - p),
                extra: Some((Extra::Heart, p)),
                ..happy
            },
            Moment::Dizzy => Pose {
                spin: Some(t * 1.4),
                sway: 2.2 * (t * 6.0).sin() * (1.0 - p),
                ..Pose::awake()
            },
        }
    }
}

/// 1 abiertos; se cierran y se abren alrededor de `t` = 0.
fn blink(t: f32) -> f32 {
    ((t / (crate::mascot::BLINK_S as f32 / 2.0)).abs()).min(1.0)
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Una visita en marcha.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Visit {
    pub moment: Moment,
    t0: f64,
    until: f64,
}

impl Visit {
    pub fn new(moment: Moment, now: f64) -> Self {
        Self {
            moment,
            t0: now,
            until: now + moment.secs(),
        }
    }

    pub fn pose(&self, now: f64, look: (f32, f32)) -> Pose {
        self.moment.pose((now - self.t0).max(0.0), look)
    }

    pub fn until(&self) -> f64 {
        self.until
    }

    pub fn done(&self, now: f64) -> bool {
        now >= self.until
    }
}

/// La visita que se ve, la que espera su turno y las caricias recientes.
#[derive(Debug, Default)]
pub struct Visits {
    showing: Option<Visit>,
    waiting: Option<(Moment, f64)>,
    pets: Vec<f64>,
    last_music: Option<f64>,
}

impl Visits {
    pub fn showing(&self) -> Option<Visit> {
        self.showing
    }

    /// Pasó `m`. Con el notch libre sale ya; si no, espera un poco (la música
    /// no: es cosa del instante). `true` si sale.
    pub fn offer(&mut self, m: Moment, mood: MascotMood, free: bool, now: f64) -> bool {
        if !m.wanted(mood) {
            return false;
        }
        if m == Moment::Music {
            if !free || self.last_music.is_some_and(|t| now - t < MUSIC_GAP_S) {
                return false;
            }
            self.last_music = Some(now);
        }
        if free {
            self.showing = Some(Visit::new(m, now));
            self.waiting = None;
        } else {
            self.waiting = Some((m, now + WAIT_S));
        }
        free
    }

    /// El notch quedó libre: sale la que esperaba, si no es tarde.
    pub fn now_free(&mut self, now: f64) -> bool {
        match self.waiting.take() {
            Some((m, until)) if now < until => {
                self.showing = Some(Visit::new(m, now));
                true
            }
            _ => false,
        }
    }

    /// Una caricia. Muchas seguidas marean; mareada, hay que esperar.
    pub fn pet(&mut self, now: f64) {
        if self.showing.is_some_and(|v| v.moment == Moment::Dizzy && !v.done(now)) {
            return;
        }
        self.pets.retain(|t| now - t < PETS_S);
        self.pets.push(now);
        let m = if self.pets.len() >= DIZZY_PETS {
            self.pets.clear();
            Moment::Dizzy
        } else {
            Moment::Petted
        };
        self.showing = Some(Visit::new(m, now));
    }

    /// El puntero llegó al notch: la visita se acorta.
    pub fn hurry(&mut self, now: f64) {
        if let Some(v) = &mut self.showing {
            v.until = v.until.min(now + HOVER_S);
        }
    }

    /// Quita la que terminó; `true` si había una.
    pub fn tick(&mut self, now: f64) -> bool {
        let ended = self.showing.is_some_and(|v| v.done(now));
        if ended {
            self.showing = None;
        }
        ended
    }

    /// Fuera la que se ve (el notch se abre, se apaga la mascota).
    pub fn clear(&mut self) {
        self.showing = None;
    }
}

/// Cuándo preocuparse por la batería del PC: una vez al bajar, y alivio al
/// enchufarlo.
#[derive(Debug, Default)]
pub struct BatteryWatch {
    worried: bool,
}

/// Con este porcentaje o menos, se preocupa.
const LOW_PERCENT: u8 = 15;
/// Y deja de contar como poca por encima de este.
const FINE_PERCENT: u8 = 20;

impl BatteryWatch {
    pub fn update(&mut self, percent: Option<u8>, plugged: bool) -> Option<Moment> {
        let percent = percent?;
        if self.worried {
            if plugged {
                self.worried = false;
                return Some(Moment::Relieved);
            }
            self.worried = percent <= FINE_PERCENT;
        } else if !plugged && percent <= LOW_PERCENT {
            self.worried = true;
            return Some(Moment::Worried);
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use MascotMood::*;

    #[test]
    fn quiet_never_visits_and_music_is_only_for_playful() {
        for m in Moment::ALL {
            let mut v = Visits::default();
            assert!(!v.offer(m, Quiet, true, 0.0), "{m:?}");
            assert_eq!(v.offer(m, Normal, true, 0.0), m != Moment::Music, "{m:?}");
            assert!(Visits::default().offer(m, Playful, true, 0.0), "{m:?}");
        }
    }

    #[test]
    fn a_visit_waits_for_the_notch_but_not_for_ever() {
        let mut v = Visits::default();
        assert!(!v.offer(Moment::Sip, Normal, false, 10.0));
        assert!(v.showing().is_none());
        assert!(v.now_free(12.0));
        assert_eq!(v.showing().unwrap().moment, Moment::Sip);
        assert!(!v.now_free(12.0), "sale una vez");
        v.offer(Moment::Proud, Normal, false, 100.0);
        assert!(!v.now_free(100.0 + WAIT_S), "ya no viene a cuento");
    }

    #[test]
    fn every_visit_ends_by_itself() {
        for m in Moment::ALL {
            let mut v = Visits::default();
            v.offer(m, Playful, true, 5.0);
            assert!(!v.tick(5.0 + m.secs() - 0.01));
            assert!(v.tick(5.0 + m.secs()) && v.showing().is_none());
            assert!(m.secs() <= 3.0, "{m:?}: es una visita, no una estancia");
        }
    }

    #[test]
    fn the_pointer_does_not_wait_for_it() {
        let mut v = Visits::default();
        v.offer(Moment::Music, Playful, true, 0.0);
        v.hurry(0.5);
        assert!(v.tick(0.5 + HOVER_S));
        // Casi acabada, no se alarga.
        v.offer(Moment::Sip, Playful, true, 10.0);
        v.hurry(12.0);
        assert!(v.tick(10.0 + Moment::Sip.secs()));
    }

    #[test]
    fn music_does_not_bring_it_with_every_song() {
        let mut v = Visits::default();
        assert!(v.offer(Moment::Music, Playful, true, 0.0));
        assert!(!v.offer(Moment::Music, Playful, true, 200.0));
        assert!(v.offer(Moment::Music, Playful, true, MUSIC_GAP_S));
    }

    #[test]
    fn too_many_pets_make_it_dizzy() {
        let mut v = Visits::default();
        let mut seen = Vec::new();
        for i in 0..5 {
            v.pet(i as f64 * 0.3);
            seen.push(v.showing().unwrap().moment);
        }
        use Moment::*;
        assert_eq!(seen, [Petted, Petted, Petted, Dizzy, Dizzy]);
        v.pet(20.0);
        assert_eq!(v.showing().unwrap().moment, Petted, "se le pasa");
        let mut slow = Visits::default();
        for i in 0..8 {
            slow.pet(i as f64 * 1.0);
            assert_eq!(slow.showing().unwrap().moment, Petted, "despacio no");
        }
    }

    #[test]
    fn worries_once_and_is_relieved_by_the_charger() {
        let mut b = BatteryWatch::default();
        assert_eq!(b.update(Some(40), false), None);
        assert_eq!(b.update(Some(15), false), Some(Moment::Worried));
        assert_eq!(b.update(Some(14), false), None, "una vez");
        assert_eq!(b.update(Some(14), true), Some(Moment::Relieved));
        assert_eq!(b.update(Some(30), true), None);
        assert_eq!(b.update(Some(10), true), None, "enchufado no preocupa");
        assert_eq!(b.update(None, false), None, "sin batería");
    }

    #[test]
    fn poses_stay_inside_the_notch() {
        for m in Moment::ALL {
            for i in 0..=100 {
                let p = Visit::new(m, 0.0).pose(m.secs() * i as f64 / 100.0, (1.0, 1.0));
                assert!(p.bob.abs() <= 4.0 && p.sway.abs() <= 3.0, "{m:?}: {p:?}");
                assert!((0.0..=1.0).contains(&p.open) && (0.0..=1.0).contains(&p.mouth), "{m:?}: {p:?}");
                assert!(p.look.abs() <= 1.0 && p.look_y.abs() <= 1.0);
                assert!(p.extra.is_none_or(|(_, t)| (0.0..=1.0).contains(&t)), "{m:?}: {p:?}");
            }
        }
    }
}
