//! Los ajustes de una sección, por el nombre de sus claves en
//! `settings.json`: volver a los de fábrica solo en ella, y deshacerlo.

use crate::settings::Settings;
use serde_json::{Map, Value};

fn map(s: &Settings) -> Map<String, Value> {
    match serde_json::to_value(s) {
        Ok(Value::Object(m)) => m,
        _ => Map::new(),
    }
}

/// `to` con las claves `keys` de `from`. Una clave que no existe se ignora.
pub fn take(keys: &[&str], from: &Settings, to: &Settings) -> Settings {
    let (from, mut out) = (map(from), map(to));
    for k in keys {
        if let (Some(v), Some(slot)) = (from.get(*k), out.get_mut(*k)) {
            *slot = v.clone();
        }
    }
    serde_json::from_value(Value::Object(out)).unwrap_or_else(|_| to.clone())
}

/// Si `a` y `b` difieren en alguna de `keys`.
pub fn differ(keys: &[&str], a: &Settings, b: &Settings) -> bool {
    a != b && take(keys, a, b) != *b
}

#[cfg(test)]
mod tests {
    use super::*;

    fn changed() -> Settings {
        let mut s = Settings {
            minimal: true,
            scale: 1.2,
            ..Settings::default()
        };
        s.water.goal_ml = 3000;
        s.pomodoro.focus_name = "Deep work".into();
        s
    }

    #[test]
    fn only_the_given_keys_go_back() {
        let s = changed();
        let r = take(&["water"], &Settings::default(), &s);
        assert_eq!(r.water, Settings::default().water);
        assert!(r.minimal && r.scale == 1.2 && r.pomodoro == s.pomodoro);
    }

    #[test]
    fn undo_gives_back_exactly_what_there_was() {
        let s = changed();
        let keys = ["water", "scale", "pomodoro"];
        let r = take(&keys, &Settings::default(), &s);
        assert_ne!(r, s);
        assert_eq!(take(&keys, &s, &r), s);
    }

    #[test]
    fn differ_looks_only_at_its_keys() {
        let (s, d) = (changed(), Settings::default());
        assert!(differ(&["water"], &s, &d) && differ(&["style", "scale"], &s, &d));
        assert!(!differ(&["style", "todo"], &s, &d));
        assert!(!differ(&["no_such_key"], &s, &d));
    }
}
