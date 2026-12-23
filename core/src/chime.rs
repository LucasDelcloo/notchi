//! Los sonidos de Notchi: notas cortas y redondas, como de marimba, y una gota
//! para el agua. Se calculan aquí en vez de llevar archivos de audio.

/// Muestras por segundo.
const RATE: u32 = 44_100;
/// Lo que tarda una nota en sonar entera: sin esto, el altavoz chasquea.
const ATTACK_S: f32 = 0.005;
/// El final se va a cero en este tiempo, por lo mismo.
const RELEASE_S: f32 = 0.04;

/// Qué se anuncia.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Chime {
    /// Acabó la concentración: sube, se ha conseguido.
    FocusDone,
    /// Acabó el descanso: dos notas que llaman.
    BreakDone,
    /// La hora de una tarea.
    Task,
    /// Toca beber: dos gotas.
    Water,
}

impl Chime {
    pub const ALL: [Chime; 4] = [Chime::FocusDone, Chime::BreakDone, Chime::Task, Chime::Water];
}

/// Una nota: cuándo empieza (s), su frecuencia y a la que resbala (Hz), lo que
/// tarda en apagarse (s) y su fuerza (0 a 1).
struct Note {
    at: f32,
    hz: f32,
    to_hz: f32,
    decay: f32,
    gain: f32,
}

const fn note(at: f32, hz: f32, decay: f32, gain: f32) -> Note {
    Note {
        at,
        hz,
        to_hz: hz,
        decay,
        gain,
    }
}

const fn drop(at: f32, hz: f32, to_hz: f32, gain: f32) -> Note {
    Note {
        at,
        hz,
        to_hz,
        decay: 0.07,
        gain,
    }
}

const C5: f32 = 523.25;
const E5: f32 = 659.26;
const G5: f32 = 783.99;
const C6: f32 = 1046.5;
const G4: f32 = 392.0;
const A5: f32 = 880.0;

/// Las notas y lo que dura todo (s).
fn score(c: Chime) -> (Vec<Note>, f32) {
    match c {
        Chime::FocusDone => (
            vec![
                note(0.0, C5, 0.22, 0.26),
                note(0.11, E5, 0.22, 0.26),
                note(0.22, G5, 0.24, 0.26),
                note(0.33, C6, 0.34, 0.22),
            ],
            1.3,
        ),
        Chime::BreakDone => (vec![note(0.0, G4, 0.2, 0.32), note(0.16, C5, 0.3, 0.32)], 1.0),
        Chime::Task => (vec![note(0.0, E5, 0.16, 0.3), note(0.12, A5, 0.28, 0.28)], 0.9),
        Chime::Water => (vec![drop(0.0, 420.0, 980.0, 0.4), drop(0.15, 560.0, 1300.0, 0.3)], 0.6),
    }
}

/// Las muestras de `c`, de -1 a 1.
fn samples(c: Chime) -> Vec<f32> {
    let (notes, secs) = score(c);
    let n = (secs * RATE as f32) as usize;
    let mut out = vec![0.0f32; n];
    for note in notes {
        let start = (note.at * RATE as f32) as usize;
        let mut phase = 0.0f32;
        for (i, s) in out.iter_mut().skip(start).enumerate() {
            let t = i as f32 / RATE as f32;
            // Las gotas resbalan hacia arriba mientras se apagan.
            let slide = 1.0 - (-t / 0.03).exp();
            let hz = note.hz + (note.to_hz - note.hz) * slide;
            phase = (phase + hz / RATE as f32).fract();
            let turn = std::f32::consts::TAU * phase;
            // Los armónicos se apagan antes: el golpe de la baqueta.
            let fade = (-t / note.decay).exp();
            let tone = turn.sin() * fade + 0.22 * (2.0 * turn).sin() * fade * fade + 0.10 * (4.0 * turn).sin() * fade.powi(5);
            *s += tone * note.gain * (t / ATTACK_S).min(1.0);
        }
    }
    for (i, s) in out.iter_mut().rev().enumerate() {
        *s *= (i as f32 / RATE as f32 / RELEASE_S).min(1.0);
    }
    out
}

/// `c` como archivo WAV (PCM de 16 bits, mono), para `PlaySound`.
pub fn wav(c: Chime) -> Vec<u8> {
    let samples = samples(c);
    let bytes = samples.len() as u32 * 2;
    let mut out = Vec::with_capacity(44 + bytes as usize);
    out.extend(b"RIFF");
    out.extend((36 + bytes).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(RATE.to_le_bytes());
    out.extend((RATE * 2).to_le_bytes());
    out.extend(2u16.to_le_bytes());
    out.extend(16u16.to_le_bytes());
    out.extend(b"data");
    out.extend(bytes.to_le_bytes());
    for s in samples {
        out.extend(((s.clamp(-1.0, 1.0) * i16::MAX as f32) as i16).to_le_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_and_never_loud() {
        for c in Chime::ALL {
            let s = samples(c);
            let secs = s.len() as f32 / RATE as f32;
            assert!((0.4..=1.5).contains(&secs), "{c:?}: {secs} s");
            let peak = s.iter().fold(0.0f32, |m, v| m.max(v.abs()));
            assert!((0.2..0.7).contains(&peak), "{c:?}: {peak}");
        }
    }

    #[test]
    fn no_clicks() {
        for c in Chime::ALL {
            let s = samples(c);
            assert!(
                s[0].abs() < 1e-3 && s[s.len() - 1].abs() < 1e-3,
                "{c:?}: empieza y acaba en silencio"
            );
            let jump = s.windows(2).fold(0.0f32, |m, w| m.max((w[1] - w[0]).abs()));
            assert!(jump < 0.15, "{c:?}: {jump}");
        }
    }

    #[test]
    fn a_wav_windows_can_read() {
        for c in Chime::ALL {
            let w = wav(c);
            assert_eq!((&w[0..4], &w[8..16], &w[36..40]), (&b"RIFF"[..], &b"WAVEfmt "[..], &b"data"[..]));
            let len = |at: usize| u32::from_le_bytes(w[at..at + 4].try_into().unwrap()) as usize;
            assert_eq!(len(4), w.len() - 8);
            assert_eq!(len(40), w.len() - 44);
        }
    }

    #[test]
    fn each_one_is_its_own() {
        for (i, a) in Chime::ALL.iter().enumerate() {
            for b in &Chime::ALL[i + 1..] {
                assert_ne!(wav(*a), wav(*b));
            }
        }
    }

    /// Para escucharlos: `CHIME_OUT=<carpeta> cargo test -p notchi-core -- --ignored listen`.
    #[test]
    #[ignore]
    fn listen() {
        let dir = std::path::PathBuf::from(std::env::var("CHIME_OUT").unwrap());
        for c in Chime::ALL {
            std::fs::write(dir.join(format!("{c:?}.wav")), wav(c)).unwrap();
        }
    }
}
