//! Conectar Claude Code: sus hooks en `~/.claude/settings.json`. Es el archivo
//! del usuario: lo que ya tuviera queda letra por letra y en su orden; solo se
//! añaden, y se quitan, las entradas de Notchi.

use serde::de::{Deserialize, Deserializer, MapAccess, Visitor};
use serde_json::value::RawValue;
use serde_json::Value;

/// Con qué se reconocen las entradas de Notchi.
const ARGS: [&str; 2] = ["--agent", "claude"];
/// Los momentos que interesan, y su filtro.
const EVENTS: [(&str, Option<&str>); 6] = [
    ("UserPromptSubmit", None),
    ("PreToolUse", None),
    (
        "Notification",
        Some("permission_prompt|elicitation_dialog|elicitation_url_dialog|agent_needs_input|idle_prompt"),
    ),
    ("Stop", None),
    ("StopFailure", None),
    ("SessionEnd", None),
];

/// Un objeto JSON que conserva el orden y el texto de sus valores.
struct Obj(Vec<(String, Box<RawValue>)>);

impl<'de> Deserialize<'de> for Obj {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = Obj;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("an object")
            }
            fn visit_map<M: MapAccess<'de>>(self, mut m: M) -> Result<Obj, M::Error> {
                let mut out = Vec::new();
                while let Some(e) = m.next_entry()? {
                    out.push(e);
                }
                Ok(Obj(out))
            }
        }
        d.deserialize_map(V)
    }
}

/// Un trozo de JSON ya escrito.
fn raw(text: String) -> Option<Box<RawValue>> {
    RawValue::from_string(text).ok()
}

/// El objeto `entries` escrito con `pad` espacios delante de cada clave.
fn write_obj(entries: &[(String, Box<RawValue>)], pad: usize) -> String {
    if entries.is_empty() {
        return "{}".into();
    }
    let p = " ".repeat(pad);
    let rows: Vec<String> = entries
        .iter()
        .map(|(k, v)| format!("{p}{}: {}", Value::from(k.as_str()), v.get()))
        .collect();
    format!("{{\n{}\n{}}}", rows.join(",\n"), " ".repeat(pad - 2))
}

fn is_ours(handler: &Value) -> bool {
    handler
        .get("args")
        .and_then(Value::as_array)
        .is_some_and(|a| a.iter().map(Value::as_str).eq(ARGS.map(Some)))
}

/// `group` sin lo de Notchi: tal cual si no hay nada suyo, `None` si no queda
/// nada.
fn strip(group: Box<RawValue>) -> Option<Box<RawValue>> {
    let Ok(mut v) = serde_json::from_str::<Value>(group.get()) else {
        return Some(group);
    };
    let Some(list) = v.get_mut("hooks").and_then(Value::as_array_mut) else {
        return Some(group);
    };
    let before = list.len();
    list.retain(|h| !is_ours(h));
    match list.len() {
        n if n == before => Some(group),
        0 => None,
        _ => raw(v.to_string()),
    }
}

/// El archivo con las entradas de Notchi para `exe`, o sin ellas. `None` si no
/// se entiende: entonces no se toca.
pub fn rewrite(text: &str, exe: Option<&str>) -> Option<String> {
    let body = text.trim_start_matches('\u{feff}');
    let bom = &text[..text.len() - body.len()];
    let mut top: Obj = if body.trim().is_empty() {
        Obj(Vec::new())
    } else {
        serde_json::from_str(body).ok()?
    };
    let at = top.0.iter().position(|(k, _)| k == "hooks");
    let old: Obj = match at {
        Some(i) => serde_json::from_str(top.0[i].1.get()).ok()?,
        None => Obj(Vec::new()),
    };
    let mut events: Vec<(String, Vec<Box<RawValue>>)> = Vec::new();
    for (name, groups) in old.0 {
        let groups: Vec<Box<RawValue>> = serde_json::from_str(groups.get()).ok()?;
        let was_empty = groups.is_empty();
        let kept: Vec<_> = groups.into_iter().filter_map(strip).collect();
        if was_empty || !kept.is_empty() {
            events.push((name, kept));
        }
    }
    if let Some(exe) = exe {
        for (event, matcher) in EVENTS {
            let group = raw(group_text(exe, matcher))?;
            match events.iter_mut().find(|(n, _)| n == event) {
                Some((_, g)) => g.push(group),
                None => events.push((event.into(), vec![group])),
            }
        }
    }
    let written: Vec<(String, Box<RawValue>)> = events
        .into_iter()
        .map(|(n, g)| {
            let rows: Vec<String> = g.iter().map(|g| format!("      {}", g.get())).collect();
            let list = if rows.is_empty() {
                "[]".into()
            } else {
                format!("[\n{}\n    ]", rows.join(",\n"))
            };
            Some((n, raw(list)?))
        })
        .collect::<Option<_>>()?;
    match (at, written.is_empty()) {
        (Some(i), true) => {
            top.0.remove(i);
        }
        (Some(i), false) => top.0[i].1 = raw(write_obj(&written, 4))?,
        (None, true) => {}
        (None, false) => top.0.push(("hooks".into(), raw(write_obj(&written, 4))?)),
    }
    let end = if body.is_empty() || body.ends_with('\n') { "\n" } else { "" };
    Some(format!("{bom}{}{end}", write_obj(&top.0, 2)))
}

fn group_text(exe: &str, matcher: Option<&str>) -> String {
    let matcher = matcher.map(|m| format!("        \"matcher\": \"{m}\",\n")).unwrap_or_default();
    let exe = Value::from(exe);
    format!(
        "{{\n{matcher}        \"hooks\": [\n          {{ \"type\": \"command\", \"command\": {exe}, \"args\": [\"{}\", \"{}\"], \"async\": true, \"timeout\": 10 }}\n        ]\n      }}",
        ARGS[0], ARGS[1]
    )
}

/// El programa de las entradas de Notchi, si está conectado.
pub fn linked_exe(text: &str) -> Option<String> {
    let v: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()?;
    let groups = v.get("hooks")?.as_object()?.values().filter_map(Value::as_array).flatten();
    let handlers = groups.filter_map(|g| g.get("hooks")?.as_array()).flatten();
    handlers
        .filter(|h| is_ours(h))
        .find_map(|h| h.get("command")?.as_str().map(str::to_string))
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXE: &str = r"C:\Users\me\AppData\Local\rustyfiles-addons\notchi\notchi-start.exe";
    const MINE: &str = r#"{
  "model": "opus",
  "zeta": { "b": 1,   "a": [1,2] },
  "hooks": {
    "Stop": [
      { "hooks": [ { "type": "command", "command": "say done" } ] }
    ]
  },
  "alpha": true
}
"#;

    #[test]
    fn adds_its_entries_and_leaves_the_rest_as_it_was() {
        let out = rewrite(MINE, Some(EXE)).unwrap();
        assert_eq!(linked_exe(&out).as_deref(), Some(EXE));
        assert!(out.contains(r#""zeta": { "b": 1,   "a": [1,2] }"#), "{out}");
        assert!(out.contains(r#"{ "hooks": [ { "type": "command", "command": "say done" } ] }"#));
        let place = |k: &str| out.find(k).unwrap();
        assert!(place("model") < place("zeta") && place("zeta") < place("\"hooks\"") && place("Stop") < place("alpha"));
        let v: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["hooks"]["Stop"].as_array().unwrap().len(), 2);
        for (event, _) in EVENTS {
            let h = &v["hooks"][event].as_array().unwrap().last().unwrap()["hooks"][0];
            assert_eq!((h["async"].as_bool(), h["command"].as_str()), (Some(true), Some(EXE)), "{event}");
        }
    }

    #[test]
    fn taking_them_out_gives_the_same_file_back() {
        let out = rewrite(MINE, Some(EXE)).unwrap();
        let same = |a: &str, b: &str| assert_eq!(serde_json::from_str::<Value>(a).unwrap(), serde_json::from_str::<Value>(b).unwrap());
        let back = rewrite(&out, None).unwrap();
        same(&back, MINE);
        assert_eq!(linked_exe(&back), None);
        let plain = "{\n  \"model\": \"opus\",\n  \"statusLine\": {\n    \"type\": \"command\"\n  }\n}";
        assert_eq!(rewrite(&rewrite(plain, Some(EXE)).unwrap(), None).unwrap(), plain);
    }

    #[test]
    fn twice_is_the_same_as_once_and_a_new_path_replaces_the_old() {
        let once = rewrite(MINE, Some(r"C:\old\notchi.exe")).unwrap();
        let moved = rewrite(&once, Some(EXE)).unwrap();
        assert!(!moved.contains("old"));
        assert_eq!(moved, rewrite(MINE, Some(EXE)).unwrap());
    }

    #[test]
    fn an_empty_file_is_fine_and_a_broken_one_is_not_touched() {
        assert_eq!(linked_exe(&rewrite("", Some(EXE)).unwrap()).as_deref(), Some(EXE));
        assert!(rewrite("\u{feff}{}", Some(EXE)).unwrap().starts_with('\u{feff}'));
        assert_eq!(rewrite("{ // a comment\n}", Some(EXE)), None);
        assert_eq!(rewrite("[1]", Some(EXE)), None);
        assert_eq!(rewrite(r#"{"hooks": 3}"#, Some(EXE)), None);
        assert_eq!(rewrite(r#"{"hooks": {"Stop": "x"}}"#, Some(EXE)), None);
    }

    #[test]
    fn a_group_shared_with_the_user_keeps_theirs() {
        let shared = r#"{"hooks":{"Stop":[{"hooks":[{"type":"command","command":"mine"},{"type":"command","command":"n.exe","args":["--agent","claude"]}]}]}}"#;
        let out = rewrite(shared, None).unwrap();
        assert!(out.contains("mine") && !out.contains("--agent"));
    }
}
