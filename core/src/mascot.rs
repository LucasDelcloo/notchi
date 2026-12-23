//! La mascota "Bolitas" del notch en reposo y cuándo se entra en reposo
//! (spec de avisos y HUDs, 5.3 y 6.5; D100).
//!
//! La mascota no tiene estado que avance: sus parpadeos y miradas salen de
//! una semilla, así que `pose(now)` y `next_change(now)` son funciones puras
//! y la app solo despierta en los instantes en que algo cambia.

/// Reposo tras este tiempo sin tocar el ratón ni el teclado.
pub const REST_AFTER_S: f64 = 90.0;
/// La mascota se duerme a este tiempo de reposo.
pub const SLEEP_AFTER_S: f64 = 60.0;
/// Un parpadeo, de abierto a abierto.
pub const BLINK_S: f64 = 0.15;
/// Una mirada a un lado, entera.
pub const GLANCE_S: f64 = 1.2;
/// Lo que tardan las pupilas en ir y volver.
pub const GLANCE_RAMP_S: f64 = 0.12;
/// El saludo al volver.
pub const GREET_S: f64 = 0.9;
/// Lo que tardan los ojos en cerrarse al dormirse.
pub const DOZE_S: f64 = 0.4;
/// El bostezo de antes de dormirse.
pub const YAWN_S: f64 = 1.8;
/// Recién dormida, se asusta: los ojos muy abiertos antes de saludar.
const STARTLE_S: f64 = 0.45;
const JUST_ASLEEP_S: f64 = 30.0;
/// Tras tanto reposo, la vuelta se celebra: el saludo dura más y da saltos.
const LONG_AWAY_S: f64 = 600.0;
const JOY_S: f64 = 1.6;

/// Lo que impide entrar en reposo.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RestBlockers {
    pub mascot_on: bool,
    pub minimal: bool,
    /// Abierto, con un aviso o un HUD, o con un arrastre encima.
    pub busy: bool,
    pub music_playing: bool,
    pub fullscreen: bool,
}

/// Si se puede entrar en reposo (spec 6.5): con la mascota activada, sin
/// minimal (no cabe en 6 dp), libre, sin música sonando y sin pantalla
/// completa.
pub fn can_rest(b: &RestBlockers) -> bool {
    b.mascot_on && !b.minimal && !b.busy && !b.music_playing && !b.fullscreen
}

/// Lo que falta para el reposo tras `idle_s` sin entrada (al menos 0).
pub fn rest_wait(idle_s: f64, after_s: f64) -> f64 {
    (after_s - idle_s).max(0.0)
}

/// Cuánto aguanta despierta a la hora `hour`: de noche, la mitad.
pub fn sleep_after_at(secs: f64, hour: u8) -> f64 {
    if (6..22).contains(&hour) {
        secs
    } else {
        secs / 2.0
    }
}

/// Lo que se ve junto a la cara.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Extra {
    Drop,
    Star,
    Sweat,
    Bolt,
    Note,
    Heart,
}

/// Cómo está la mascota en un instante.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    /// 1 abiertos, 0 cerrados.
    pub open: f32,
    /// Hacia dónde miran las pupilas: -1 izquierda, 1 derecha.
    pub look: f32,
    /// 0 despierta, 1 dormida (ojos en arco).
    pub asleep: f32,
    /// 1 mientras saluda (ojos sonrientes).
    pub smile: f32,
    /// Opacidad de los mofletes.
    pub cheeks: f32,
    /// Hacia dónde miran, de arriba (-1) a abajo (1).
    pub look_y: f32,
    /// La boca: 0 no se ve, 1 abierta del todo.
    pub mouth: f32,
    /// Cuánto se agrandan los ojos (0 a 1): un susto.
    pub wide: f32,
    /// Las cejas de preocupación (0 a 1).
    pub brow: f32,
    /// Lo que se mueve la cara entera, hacia abajo y a la derecha (dp).
    pub bob: f32,
    pub sway: f32,
    /// Mareada: las vueltas que llevan los ojos en espiral.
    pub spin: Option<f32>,
    /// Lo que la acompaña y por dónde va (0 a 1).
    pub extra: Option<(Extra, f32)>,
}

impl Pose {
    /// Despierta, mirando al frente.
    pub fn awake() -> Self {
        Self {
            open: 1.0,
            look: 0.0,
            asleep: 0.0,
            smile: 0.0,
            cheeks: 0.75,
            look_y: 0.0,
            mouth: 0.0,
            wide: 0.0,
            brow: 0.0,
            bob: 0.0,
            sway: 0.0,
            spin: None,
            extra: None,
        }
    }
}

/// Cómo saluda al volver el usuario.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Greeting {
    Usual,
    /// Se acababa de dormir.
    Startled,
    /// Llevaba mucho esperando.
    Joyful,
}

impl Greeting {
    fn secs(self) -> f64 {
        match self {
            Greeting::Usual => GREET_S,
            Greeting::Startled => STARTLE_S + GREET_S,
            Greeting::Joyful => JOY_S,
        }
    }
}

/// La mascota desde que entró en reposo.
#[derive(Clone, Debug)]
pub struct Mascot {
    entered: f64,
    seed: u32,
    sleep_after: f64,
    greet_at: Option<(f64, Greeting)>,
}

impl Mascot {
    pub fn new(now: f64, seed: u32, sleep_after: f64) -> Self {
        Self {
            entered: now,
            seed,
            sleep_after,
            greet_at: None,
        }
    }

    /// Cuándo entró en reposo.
    pub fn entered(&self) -> f64 {
        self.entered
    }

    fn sleep_at(&self) -> f64 {
        self.entered + self.sleep_after
    }

    fn yawn_at(&self) -> f64 {
        (self.sleep_at() - YAWN_S).max(self.entered)
    }

    /// Los parpadeos hasta dormirse: cuándo empiezan y, si tras él mira a un
    /// lado, hacia dónde (más o menos uno de cada tres).
    pub(crate) fn blinks(&self) -> impl Iterator<Item = (f64, Option<f32>)> + '_ {
        let mut rng = self.seed | 1;
        let mut t = self.entered;
        let end = self.yawn_at();
        std::iter::from_fn(move || {
            t += 4.0 + (xorshift(&mut rng) % 2001) as f64 / 1000.0;
            let r = xorshift(&mut rng);
            let glance = r.is_multiple_of(3).then_some(if r & 8 == 0 { -1.0 } else { 1.0 });
            (t + BLINK_S <= end).then_some((t, glance))
        })
    }

    /// La pose en `now`.
    pub fn pose(&self, now: f64) -> Pose {
        if let Some((g, how)) = self.greet_at.filter(|(g, _)| now >= *g) {
            let t = now - g;
            if how == Greeting::Startled && t < STARTLE_S {
                let wide = 1.0 - (t / STARTLE_S) as f32;
                return Pose {
                    wide,
                    bob: -2.0 * wide,
                    ..Pose::awake()
                };
            }
            let bob = match how {
                Greeting::Joyful => -((t / 0.4 * std::f64::consts::PI).sin().abs() * 4.0 * (1.0 - t / JOY_S).max(0.0)) as f32,
                _ => 0.0,
            };
            return Pose {
                smile: 1.0,
                cheeks: 0.9,
                bob,
                ..Pose::awake()
            };
        }
        let asleep = smoothstep(((now - self.sleep_at()) / DOZE_S) as f32);
        let mut open = 1.0;
        let mut look = 0.0;
        for (b, glance) in self.blinks() {
            if b > now {
                break;
            }
            let t = (now - b) / BLINK_S;
            if t < 1.0 {
                // Se cierran hasta la mitad y se vuelven a abrir.
                open = ((t - 0.5).abs() * 2.0) as f32;
            }
            if let Some(dir) = glance {
                let g = now - (b + BLINK_S);
                if (0.0..GLANCE_S).contains(&g) {
                    let ramp = (g / GLANCE_RAMP_S).min((GLANCE_S - g) / GLANCE_RAMP_S).min(1.0);
                    look = dir * smoothstep(ramp as f32);
                }
            }
        }
        // El bostezo: la boca se abre y se cierra, y los ojos se entornan.
        let yawn = ((now - self.yawn_at()) / (self.sleep_at() - self.yawn_at()).max(0.01)) as f32;
        let yawn = if (0.0..1.0).contains(&yawn) {
            smoothstep((yawn.min(1.0 - yawn)) * 3.0)
        } else {
            0.0
        };
        Pose {
            open: open.min(1.0 - asleep).min(1.0 - 0.7 * yawn),
            look: look * (1.0 - asleep),
            asleep,
            mouth: yawn,
            cheeks: 0.75 + (0.5 - 0.75) * asleep,
            ..Pose::awake()
        }
    }

    /// Los instantes en que la pose empieza o deja de cambiar.
    fn changes(&self) -> Vec<f64> {
        if let Some((g, how)) = self.greet_at {
            return vec![g, g + STARTLE_S.min(how.secs()), g + how.secs()];
        }
        let mut v = Vec::new();
        for (b, glance) in self.blinks() {
            v.extend([b, b + BLINK_S]);
            if glance.is_some() {
                let g = b + BLINK_S;
                v.extend([g + GLANCE_RAMP_S, g + GLANCE_S - GLANCE_RAMP_S, g + GLANCE_S]);
            }
        }
        v.extend([self.yawn_at(), self.sleep_at(), self.sleep_at() + DOZE_S]);
        v
    }

    /// El siguiente instante tras `now` en que la pose cambia, o `None` si
    /// ya no cambiará (dormida y quieta).
    pub fn next_change(&self, now: f64) -> Option<f64> {
        self.changes().into_iter().filter(|t| *t > now).reduce(f64::min)
    }

    /// Si en `now` la pose se está moviendo (hay que pedir frames): un
    /// parpadeo, las pupilas yendo o volviendo, los ojos cerrándose.
    pub fn animating(&self, now: f64) -> bool {
        if let Some((g, how)) = self.greet_at {
            return match how {
                Greeting::Usual => false,
                Greeting::Startled => now < g + STARTLE_S,
                Greeting::Joyful => now < g + JOY_S,
            };
        }
        let dozing = (self.yawn_at()..self.sleep_at() + DOZE_S).contains(&now);
        dozing
            || self.blinks().take_while(|(b, _)| *b <= now).any(|(b, glance)| {
                let g = b + BLINK_S;
                now < g
                    || glance.is_some()
                        && ((g..g + GLANCE_RAMP_S).contains(&now) || (g + GLANCE_S - GLANCE_RAMP_S..g + GLANCE_S).contains(&now))
            })
    }

    /// Volvió el usuario: saluda, según lo que la pille haciendo.
    pub fn greet(&mut self, now: f64) {
        let asleep = now - self.sleep_at();
        let how = if now - self.entered >= LONG_AWAY_S {
            Greeting::Joyful
        } else if (0.0..JUST_ASLEEP_S).contains(&asleep) {
            Greeting::Startled
        } else {
            Greeting::Usual
        };
        self.greet_at = Some((now, how));
    }

    /// Ya saluda (o terminó de hacerlo).
    pub fn greeting(&self) -> bool {
        self.greet_at.is_some()
    }

    /// El saludo terminó.
    pub fn greeting_done(&self, now: f64) -> bool {
        self.greet_at.is_some_and(|(g, how)| now >= g + how.secs())
    }
}

/// Xorshift32: los intervalos de los parpadeos, sin dependencias.
fn xorshift(s: &mut u32) -> u32 {
    let mut x = *s;
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    *s = x;
    x
}

fn smoothstep(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blinks_every_four_to_six_seconds() {
        for seed in [1, 42, 9_000_001] {
            let m = Mascot::new(100.0, seed, SLEEP_AFTER_S);
            let starts: Vec<f64> = m.blinks().map(|b| b.0).filter(|t| *t < 150.0).collect();
            assert!(starts.len() >= 8, "{seed}: {starts:?}");
            let mut prev = 100.0;
            for t in &starts {
                let gap = t - prev;
                assert!((4.0..=6.0).contains(&gap), "{seed}: {gap}");
                prev = *t;
            }
            let mid = starts[0] + BLINK_S / 2.0;
            assert!(m.pose(mid).open < 0.2);
            assert!(m.pose(starts[0] - 0.5).open > 0.99);
        }
    }

    #[test]
    fn about_one_blink_in_three_is_a_glance() {
        let m = Mascot::new(0.0, 7, 400.0);
        let all: Vec<(f64, Option<f32>)> = m.blinks().filter(|b| b.0 < 300.0).collect();
        let glances = all.iter().filter(|b| b.1.is_some()).count() as f64 / all.len() as f64;
        assert!((0.2..=0.5).contains(&glances), "{glances}");
        let (t, dir) = all.iter().find_map(|(t, d)| d.map(|d| (*t, d))).unwrap();
        let held = m.pose(t + BLINK_S + GLANCE_S / 2.0);
        assert!(held.look.abs() > 0.9 && held.look.signum() == dir.signum());
    }

    #[test]
    fn falls_asleep_after_a_minute() {
        let m = Mascot::new(0.0, 3, SLEEP_AFTER_S);
        let p = m.pose(SLEEP_AFTER_S + DOZE_S);
        assert_eq!((p.asleep, p.open), (1.0, 0.0));
        assert!((p.cheeks - 0.5).abs() < 1e-6);
        assert_eq!(m.next_change(SLEEP_AFTER_S + DOZE_S), None);
        assert!(!m.animating(SLEEP_AFTER_S + 30.0));
        assert!(m.next_change(1.0).is_some_and(|t| t > 1.0));
    }

    #[test]
    fn greeting_smiles_then_ends() {
        let mut m = Mascot::new(0.0, 5, SLEEP_AFTER_S);
        m.greet(120.0);
        let p = m.pose(120.1);
        assert_eq!((p.smile, p.asleep, p.open), (1.0, 0.0, 1.0));
        assert!((p.cheeks - 0.9).abs() < 1e-6);
        assert!(!m.greeting_done(120.0 + GREET_S - 0.01));
        assert!(m.greeting_done(120.0 + GREET_S));
        assert_eq!(m.next_change(120.5), Some(120.0 + GREET_S));
        assert!(!m.animating(120.1), "quieta mientras sonríe");
    }

    #[test]
    fn yawns_before_falling_asleep() {
        let m = Mascot::new(0.0, 3, SLEEP_AFTER_S);
        let mid = m.pose(SLEEP_AFTER_S - YAWN_S / 2.0);
        assert!(mid.mouth > 0.9 && mid.open < 0.4, "{mid:?}");
        assert!(m.animating(SLEEP_AFTER_S - 1.0));
        assert_eq!(m.pose(SLEEP_AFTER_S - YAWN_S - 0.5).mouth, 0.0);
        assert_eq!(m.pose(SLEEP_AFTER_S + 5.0).mouth, 0.0);
    }

    #[test]
    fn startled_when_just_asleep_and_joyful_after_long() {
        let mut m = Mascot::new(0.0, 5, SLEEP_AFTER_S);
        m.greet(65.0);
        let p = m.pose(65.05);
        assert!(p.wide > 0.8 && p.smile == 0.0 && m.greeting(), "{p:?}");
        assert_eq!(m.pose(65.0 + STARTLE_S + 0.1).smile, 1.0);
        assert!(m.greeting_done(65.0 + STARTLE_S + GREET_S));
        let mut m = Mascot::new(0.0, 5, SLEEP_AFTER_S);
        m.greet(LONG_AWAY_S);
        assert!(m.pose(LONG_AWAY_S + 0.2).bob < -3.0 && m.animating(LONG_AWAY_S + 0.2));
        assert!(m.greeting_done(LONG_AWAY_S + JOY_S) && !m.animating(LONG_AWAY_S + JOY_S));
    }

    #[test]
    fn sleepier_at_night() {
        assert_eq!(sleep_after_at(60.0, 14), 60.0);
        assert_eq!(sleep_after_at(60.0, 23), 30.0);
        assert_eq!(sleep_after_at(60.0, 5), 30.0);
        assert_eq!(sleep_after_at(60.0, 6), 60.0);
    }

    #[test]
    fn minimal_never_rests() {
        let free = RestBlockers {
            mascot_on: true,
            ..Default::default()
        };
        assert!(can_rest(&free));
        assert!(!can_rest(&RestBlockers { minimal: true, ..free }));
        assert!(!can_rest(&RestBlockers { mascot_on: false, ..free }));
        assert!(!can_rest(&RestBlockers { busy: true, ..free }));
        assert!(!can_rest(&RestBlockers {
            music_playing: true,
            ..free
        }));
        assert!(!can_rest(&RestBlockers { fullscreen: true, ..free }));
    }

    #[test]
    fn rest_wait_counts_down() {
        assert_eq!(rest_wait(30.0, 90.0), 60.0);
        assert_eq!(rest_wait(120.0, 90.0), 0.0);
    }
}
