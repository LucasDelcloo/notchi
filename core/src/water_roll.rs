//! Cifras que ruedan, como las de un cuentakilómetros: los litros de la
//! página Agua al beber.

/// Lo que tardan en llegar (s).
pub const ROLL_S: f64 = 0.3;
/// Puestos: centenas, decenas, unidades, décimas y centésimas.
pub const PLACES: usize = 5;
/// El de las unidades; los de después van tras la coma.
pub const ONES: usize = 2;

/// Un puesto: qué cifra enseña (2.5 es a medio camino del 2 al 3) y cuánto se
/// ve (0 a 1; "0.5" no tiene centésimas).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Place {
    pub digit: f32,
    pub shown: f32,
}

/// Un número que rueda hasta su valor.
#[derive(Clone, Copy, Debug, Default)]
pub struct Roll {
    value: Option<u32>,
    from: [Place; PLACES],
    to: [Place; PLACES],
    t0: f64,
}

impl Roll {
    /// Enseña `hundredths` (125 es 1.25) en el acto.
    pub fn snap(&mut self, hundredths: u32) {
        let to = places(hundredths);
        *self = Self {
            value: Some(hundredths),
            from: to,
            to,
            t0: 0.0,
        };
    }

    /// Rueda hasta `hundredths` desde donde esté. Siempre hacia delante.
    pub fn roll(&mut self, hundredths: u32, now: f64) {
        if self.value.is_none() {
            return self.snap(hundredths);
        }
        if self.value == Some(hundredths) {
            return;
        }
        let mut from = self.at(now);
        let mut to = places(hundredths);
        for (a, b) in from.iter_mut().zip(&mut to) {
            if a.shown <= 0.0 {
                // No se veía: aparece ya con su cifra.
                a.digit = b.digit;
            }
            a.digit %= 10.0;
            if b.digit < a.digit {
                b.digit += 10.0;
            }
        }
        *self = Self {
            value: Some(hundredths),
            from,
            to,
            t0: now,
        };
    }

    pub fn value(&self) -> Option<u32> {
        self.value
    }

    /// Cuánto se ha hecho del camino (0 a 1): sale rápido y frena al llegar.
    fn progress(&self, now: f64) -> f32 {
        let left = 1.0 - ((now - self.t0) / ROLL_S).clamp(0.0, 1.0) as f32;
        1.0 - left * left * left
    }

    pub fn at(&self, now: f64) -> [Place; PLACES] {
        if self.done(now) {
            return self.to;
        }
        let t = self.progress(now);
        std::array::from_fn(|i| Place {
            digit: self.from[i].digit + (self.to[i].digit - self.from[i].digit) * t,
            shown: self.from[i].shown + (self.to[i].shown - self.from[i].shown) * t,
        })
    }

    pub fn done(&self, now: f64) -> bool {
        self.from == self.to || now - self.t0 >= ROLL_S
    }
}

/// Las cifras de `hundredths`, sin ceros a la izquierda de las unidades ni al
/// final de los decimales, como `fmt_liters`.
fn places(hundredths: u32) -> [Place; PLACES] {
    let mut rest = hundredths;
    let mut out = [Place::default(); PLACES];
    for p in out.iter_mut().rev() {
        p.digit = (rest % 10) as f32;
        rest /= 10;
    }
    let shown = [
        hundredths >= 10_000,
        hundredths >= 1_000,
        true,
        !hundredths.is_multiple_of(100),
        !hundredths.is_multiple_of(10),
    ];
    for (p, on) in out.iter_mut().zip(shown) {
        p.shown = if on { 1.0 } else { 0.0 };
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(p: [Place; PLACES]) -> String {
        let mut s = String::new();
        for (i, p) in p.iter().enumerate().filter(|(_, p)| p.shown == 1.0) {
            if i == ONES + 1 {
                s.push('.');
            }
            s.push(char::from(b'0' + (p.digit as u8 % 10)));
        }
        s
    }

    #[test]
    fn at_rest_it_reads_like_the_plain_number() {
        for ml in (0..=120_000).step_by(10) {
            let mut r = Roll::default();
            r.snap(ml / 10);
            let plain = crate::water::fmt_liters(ml).replace(',', ".").replace(" L", "");
            assert_eq!(read(r.at(0.0)), plain);
        }
    }

    #[test]
    fn it_rolls_forward_and_lands_on_the_number() {
        let mut r = Roll::default();
        r.snap(75);
        r.roll(100, 5.0);
        assert!(!r.done(5.1));
        let mid = r.at(5.1);
        assert!(mid[ONES].digit > 0.0 && mid[ONES].digit < 1.0);
        assert!(mid[ONES + 1].digit > 7.0, "del 7 al 0 pasando por el 9");
        assert!(r.done(6.0));
        assert_eq!(read(r.at(6.0)), "1");
    }

    #[test]
    fn a_second_sip_halfway_does_not_jump() {
        let mut r = Roll::default();
        r.snap(25);
        r.roll(50, 1.0);
        let before = r.at(1.08);
        r.roll(75, 1.08);
        for (a, b) in before.iter().zip(r.at(1.08)) {
            assert!((a.shown - b.shown).abs() < 1e-4);
            assert!(a.shown == 0.0 || (a.digit % 10.0 - b.digit).abs() < 1e-3);
        }
        assert_eq!(read(r.at(9.0)), "0.75");
    }

    #[test]
    fn the_same_number_does_not_start_again() {
        let mut r = Roll::default();
        r.roll(25, 1.0);
        assert!(r.done(1.0), "lo primero que se ve no rueda");
        r.roll(50, 2.0);
        r.roll(50, 2.29);
        assert!(r.done(2.31));
    }
}
