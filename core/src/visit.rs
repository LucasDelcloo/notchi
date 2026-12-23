//! Las visitas de la mascota: un par de segundos en el notch cuando pasa algo
//! (beber, acabar una concentración, poca batería) o cuando se la acaricia.
//! Cada una es una función pura del tiempo y se acaba sola: entre visitas no
//! hay nada que mover ni temporizador en marcha.

use crate::mascot::{ducking, hops, rising, Extra, Pose, DUCK_S, ENTER_S, MORPH_S};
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
        let morph = MORPH_S as f32;
        let happy = Pose::happy();
        match self {
            // La gota llega, la mascota abre la boca y sonríe.
            Moment::Sip if p < 0.45 => Pose {
                mouth: smooth((p - 0.15) / 0.2),
                extra: Some((Extra::Drop, p / 0.45)),
                ..Pose::awake()
            },
            // Traga: la boca se cierra, se encoge un poco y sonríe.
            Moment::Sip => {
                let t = t - 0.45 * self.secs() as f32;
                let gulp = Pose {
                    mouth: 1.0,
                    ..Pose::awake()
                };
                let (_, stretch) = hops(t, 0.6, 0.0, 0);
                gulp.toward(Pose { stretch, ..happy }, t / morph)
            }
            Moment::Proud => {
                let (bob, stretch) = hops(t, 0.45, 4.0, 4);
                Pose {
                    bob,
                    stretch,
                    extra: Some((Extra::Star, p)),
                    ..happy
                }
            }
            Moment::Worried => Pose {
                brow: smooth(p / 0.12),
                look: 0.8 * (t * 2.4).sin(),
                extra: Some((Extra::Sweat, (t / 1.3).fract())),
                cheeks: 0.4,
                ..Pose::awake()
            },
            // Suelta el aire: se estira y vuelve despacio.
            Moment::Relieved => Pose {
                stretch: 0.08 * (std::f32::consts::PI * (t / 0.9).min(1.0)).sin(),
                extra: Some((Extra::Bolt, p)),
                ..happy
            },
            // La cabeza va de lado a lado y baja en cada golpe.
            Moment::Music => {
                let on = smooth(t / 0.4) * smooth((self.secs() as f32 - t) / 0.4);
                let beat = (t * 4.5).sin();
                Pose {
                    bob: 1.4 * on * beat.abs(),
                    sway: 1.8 * on * beat,
                    tilt: 7.0 * on * beat,
                    stretch: -0.05 * on * beat.abs(),
                    extra: Some((Extra::Note, (t / 1.5).fract())),
                    ..happy
                }
            }
            // Los ojos van primero al puntero; la cabeza se ladea detrás.
            Moment::Curious => Pose {
                open: blink(t - 1.3),
                look: look.0,
                look_y: look.1,
                tilt: 8.0 * look.0 * smooth((t - 0.1) / 0.25),
                ..Pose::awake()
            },
            // Se aplasta bajo la mano y vuelve.
            Moment::Petted => Pose {
                cheeks: 1.0,
                bob: 0.8 * smooth(p / 0.1) * (1.0 - p),
                stretch: -0.14 * smooth(t / 0.12) * smooth((0.45 - t) / 0.3),
                extra: Some((Extra::Heart, p)),
                ..happy
            },
            Moment::Dizzy => Pose {
                // Al final se le pasa y abre los ojos.
                open: smooth((t - 1.6) / 0.2),
                spin: Some(t * 1.4),
                sway: 2.2 * (t * 6.0).sin() * (1.0 - p),
                tilt: 6.0 * (t * 6.0 - 0.8).sin() * (1.0 - p),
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
    /// La visita que interrumpió, por dónde iba y lo escondida que estaba:
    /// su cara es la primera.
    before: Option<(Moment, f64, f32)>,
    /// Si llega asomándose, y si al acabar se agacha: no cuando la mascota ya
    /// estaba, o se queda.
    enters: bool,
    leaves: bool,
}

impl Visit {
    /// Una visita desde `now`; `here`, si la mascota ya se veía (en reposo).
    pub fn new(moment: Moment, now: f64, here: bool) -> Self {
        // Tras saludar, o bajo la mano, ya estaba.
        let enters = !here && !matches!(moment, Moment::Curious | Moment::Petted | Moment::Dizzy);
        let leaves = !here;
        let t0 = now + if enters { ENTER_S } else { 0.0 };
        Self {
            moment,
            t0,
            until: t0 + moment.secs() + if leaves { DUCK_S } else { 0.0 },
            before: None,
            enters,
            leaves,
        }
    }

    /// Lo escondida que está bajo el borde.
    fn hidden(&self, now: f64) -> f32 {
        let start = match self.before {
            Some((_, _, h)) => h * (1.0 - smooth(((now - self.t0) / MORPH_S) as f32)),
            None if self.enters => rising(now - (self.t0 - ENTER_S)),
            None => 0.0,
        };
        let end = if self.leaves { ducking(now - (self.until - DUCK_S)) } else { 0.0 };
        start.max(end)
    }

    pub fn pose(&self, now: f64, look: (f32, f32)) -> Pose {
        let t = (now - self.t0).max(0.0);
        let from = match self.before {
            Some((m, t, _)) => m.pose(t, look),
            // Viene de saludar, sonriendo.
            None if self.moment == Moment::Curious => Pose::happy(),
            None => Pose::awake(),
        };
        Pose {
            hidden: self.hidden(now),
            ..from.toward(self.moment.pose(t, look), (t / MORPH_S) as f32)
        }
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
    /// La mascota ya se ve, en reposo: las visitas ni llegan ni se van.
    pub here: bool,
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
            self.showing = Some(Visit::new(m, now, self.here));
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
                self.showing = Some(Visit::new(m, now, self.here));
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
        let before = self.showing.map(|v| (v.moment, (now - v.t0).max(0.0), v.hidden(now)));
        self.showing = Some(Visit {
            before,
            ..Visit::new(m, now, self.here)
        });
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
            let end = v.showing().unwrap().until();
            assert!(end <= 5.0 + ENTER_S + m.secs() + DUCK_S);
            assert!(!v.tick(end - 0.01));
            assert!(v.tick(end) && v.showing().is_none());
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
        let end = v.showing().unwrap().until();
        v.hurry(12.0);
        assert!(v.tick(end));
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

    /// Lo más que cambia la cara entre dos frames de 1/60 s.
    fn biggest_step(a: &Pose, b: &Pose) -> f32 {
        let ((ao, ab), (bo, bb)) = (a.lids(), b.lids());
        [
            ao - bo,
            ab - bb,
            a.mouth - b.mouth,
            (a.bob - b.bob) / 4.0,
            (a.sway - b.sway) / 4.0,
            (a.tilt - b.tilt) / 8.0,
            (a.stretch - b.stretch) * 5.0,
            a.hidden - b.hidden,
        ]
        .into_iter()
        .fold(0.0, |m, d| m.max(d.abs()))
    }

    #[test]
    fn the_face_never_jumps() {
        for m in Moment::ALL {
            let v = Visit::new(m, 0.0, false);
            let frames = (v.until() * 60.0) as usize;
            for i in 0..frames {
                let at = |i: usize| v.pose(i as f64 / 60.0, (1.0, 1.0));
                let step = biggest_step(&at(i), &at(i + 1));
                assert!(step <= 0.4, "{m:?} at {i}: {step}");
            }
        }
    }

    #[test]
    fn peeks_in_and_ducks_out_unless_it_was_there() {
        let hidden = |v: &Visit, t: f64| v.pose(t, (0.0, 0.0)).hidden;
        let v = Visit::new(Moment::Proud, 0.0, false);
        assert_eq!((hidden(&v, 0.0), hidden(&v, ENTER_S)), (1.0, 0.0));
        assert_eq!((hidden(&v, v.until() - DUCK_S), hidden(&v, v.until())), (0.0, 1.0));
        // En reposo ya se veía, y se sigue viendo.
        let v = Visit::new(Moment::Proud, 0.0, true);
        assert_eq!(v.until(), Moment::Proud.secs());
        assert!((0..=24).all(|i| hidden(&v, i as f64 / 10.0) == 0.0));
        // Tras el saludo se queda, y luego se va.
        let v = Visit::new(Moment::Curious, 0.0, false);
        assert_eq!((hidden(&v, 0.0), hidden(&v, v.until())), (0.0, 1.0));
        // Con el puntero encima se va antes, también agachándose.
        let mut all = Visits::default();
        all.offer(Moment::Sip, Normal, true, 0.0);
        all.hurry(1.0);
        let v = all.showing().unwrap();
        assert_eq!((hidden(&v, 1.0 + HOVER_S - DUCK_S), hidden(&v, 1.0 + HOVER_S)), (0.0, 1.0));
    }

    #[test]
    fn a_new_visit_starts_from_the_face_of_the_last() {
        let mut v = Visits::default();
        v.offer(Moment::Worried, Normal, true, 0.0);
        let before = v.showing().unwrap().pose(1.0, (0.0, 0.0));
        v.pet(1.0);
        let after = v.showing().unwrap().pose(1.0, (0.0, 0.0));
        assert!(biggest_step(&before, &after) < 1e-5 && before.brow == after.brow);
    }

    #[test]
    fn poses_stay_inside_the_notch() {
        for m in Moment::ALL {
            for i in 0..=100 {
                let v = Visit::new(m, 0.0, false);
                let p = v.pose(v.until() * i as f64 / 100.0, (1.0, 1.0));
                assert!(p.bob.abs() <= 4.0 && p.sway.abs() <= 3.0, "{m:?}: {p:?}");
                assert!(p.tilt.abs() <= 8.0 && p.stretch.abs() <= 0.16, "{m:?}: {p:?}");
                assert!((0.0..=1.0).contains(&p.open) && (0.0..=1.0).contains(&p.mouth), "{m:?}: {p:?}");
                assert!(p.look.abs() <= 1.0 && p.look_y.abs() <= 1.0);
                assert!(p.extra.is_none_or(|(_, t)| (0.0..=1.0).contains(&t)), "{m:?}: {p:?}");
            }
        }
    }
}
