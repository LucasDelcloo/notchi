//! La página de un grupo de los ajustes: sus secciones, una debajo de otra,
//! y el deslizamiento hasta la que se elige en la lista.

/// Dónde empieza cada sección, y el alto de todas.
pub fn stack(heights: &[f32]) -> (Vec<f32>, f32) {
    let mut y = 0.0;
    let tops = heights
        .iter()
        .map(|h| {
            let top = y;
            y += h;
            top
        })
        .collect();
    (tops, y)
}

/// La sección que se está leyendo. La línea de lectura baja con la página:
/// arriba del todo es la primera, y abajo del todo la última, aunque sea tan
/// corta que nunca llegue a lo alto de la ventana.
pub fn reading(tops: &[f32], height: f32, scroll: f32, view: f32) -> usize {
    let most = height - view;
    let part = if most > 0.0 { (scroll / most).clamp(0.0, 1.0) } else { 0.0 };
    let line = scroll + view * part;
    tops.iter().rposition(|top| *top <= line).unwrap_or(0)
}

/// Cómo de deprisa llega: a unos 0,3 s ya está casi, y luego frena.
const STIFF: f32 = 15.0;
/// A menos de esto (dp), y casi parada, se da por llegada.
const NEAR: f32 = 0.4;
/// Un fotograma que tardó más cuenta como este (s): que no dé un salto.
const SLOW: f64 = 0.05;

/// Va hacia un sitio como un muelle que no rebota: arranca suave, frena al
/// llegar y, si a medio camino cambia el destino, sigue con la velocidad que
/// llevaba.
#[derive(Clone, Copy, Debug)]
pub struct Glide {
    speed: f32,
    last: f64,
}

impl Glide {
    pub fn new(now: f64) -> Self {
        Self { speed: 0.0, last: now }
    }

    /// De `from` hacia `to` hasta `now`; `None` si ya llegó.
    pub fn step(&mut self, from: f32, to: f32, now: f64) -> Option<f32> {
        let dt = (now - self.last).clamp(0.0, SLOW) as f32;
        self.last = now;
        let away = from - to;
        let push = self.speed + STIFF * away;
        let fade = (-STIFF * dt).exp();
        let next = (away + push * dt) * fade;
        self.speed = (self.speed - STIFF * push * dt) * fade;
        (next.abs() > NEAR || self.speed.abs() > 20.0).then_some(to + next)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sections_follow_one_another() {
        assert_eq!(stack(&[300.0, 200.0, 50.0]), (vec![0.0, 300.0, 500.0], 550.0));
    }

    #[test]
    fn every_section_gets_its_turn_while_scrolling() {
        let (tops, height) = stack(&[700.0, 200.0, 180.0, 900.0, 120.0]);
        let view = 500.0;
        let mut seen = Vec::new();
        for y in 0..=(height - view) as i32 {
            let i = reading(&tops, height, y as f32, view);
            if seen.last() != Some(&i) {
                seen.push(i);
            }
        }
        assert_eq!(seen, [0, 1, 2, 3, 4]);
        assert_eq!(reading(&tops[..2], 400.0, 0.0, view), 0, "todo cabe");
    }

    fn run(from: f32, to: f32, fps: f64) -> Vec<f32> {
        let mut glide = Glide::new(0.0);
        let mut at = vec![from];
        for i in 1.. {
            match glide.step(at[at.len() - 1], to, i as f64 / fps) {
                Some(y) => at.push(y),
                None => return at,
            }
            assert!(i < 200, "no llega");
        }
        at
    }

    #[test]
    fn glides_there_without_jumps_or_overshooting() {
        for (from, to) in [(0.0, 1800.0), (900.0, 40.0), (0.0, 30.0)] {
            let at = run(from, to, 60.0);
            let secs = at.len() as f32 / 60.0;
            assert!((0.2..1.0).contains(&secs), "{from} -> {to}: {secs}");
            let whole = (to - from).abs();
            for w in at.windows(2) {
                let step = (w[1] - w[0]) * (to - from).signum();
                assert!((-0.01..whole * 0.11).contains(&step), "{step}");
            }
            assert!((at[1] - at[0]).abs() < whole * 0.03, "arranca suave");
        }
        // Da igual a cuántos fotogramas por segundo.
        let half = |fps: f64| run(0.0, 1000.0, fps)[(fps * 0.2) as usize];
        assert!((half(60.0) - half(30.0)).abs() < 1.0);
    }

    #[test]
    fn a_new_target_keeps_the_speed() {
        let mut glide = Glide::new(0.0);
        let mut y = 0.0;
        let mut step = 0.0;
        for i in 1..=8 {
            let next = glide.step(y, 1000.0, i as f64 / 60.0).unwrap();
            step = next - y;
            y = next;
        }
        let next = glide.step(y, 1400.0, 9.0 / 60.0).unwrap();
        assert!(next - y >= step * 0.8, "{step} -> {}", next - y);
    }
}
