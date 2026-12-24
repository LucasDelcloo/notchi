//! El botón que devuelve una sección a los ajustes de fábrica, junto a su
//! título. Solo sale si hay algo que devolver, y después es "Deshacer".

use super::super::controls::{link_button, Ctl};
use super::super::Section;
use crate::ui::{wid_n, Ui};
use notchi_core::defaults::{differ, take};
use notchi_core::geom::Rect;
use notchi_core::settings::Settings;
use notchi_core::settings_layout::PAD;
use notchi_core::t;

/// Lo que se cambia en cada sección, con su nombre en `settings.json`. Una
/// clave que esta versión no tiene se ignora.
fn keys(s: Section) -> &'static [&'static str] {
    match s {
        // Sin el idioma ni el arranque con Windows: no son gustos del notch.
        Section::General => &["hover", "hover_close", "lift_on_hover", "right_click"],
        Section::Display => &["monitor", "scale"],
        Section::Appearance => &[
            "style",
            "frost_glass",
            "liquid_glass",
            "follow_rusty_skin",
            "minimal",
            "closed_battery",
            "clock_date",
            "time_format",
            "date_format",
            "hide_fullscreen",
            "hide_in_capture",
        ],
        Section::Pages => &["pages", "keep_clipboard"],
        Section::Notices => &["notices", "alert_sound", "huds", "moves", "agents"],
        Section::Devices => &["devices"],
        Section::Mascot => &[
            "mascot",
            "mascot_after_s",
            "mascot_kind",
            "mascot_tint",
            "mascot_name",
            "agent_mascots",
            "mascot_mood",
        ],
        Section::Music => &["lyrics_online", "equalizer", "video_thumb"],
        Section::Pomodoro => &["pomodoro"],
        Section::Water => &["water"],
        Section::Todo => &["todo"],
        Section::About => &[],
    }
}

/// Los ajustes de antes de restablecer, mientras se pueda deshacer.
#[derive(Default)]
pub struct Reset {
    undo: Option<(Section, Settings)>,
}

impl Reset {
    /// Dibuja el botón de `section`, a la derecha del título; devuelve los
    /// ajustes si se pulsó.
    pub fn draw(&mut self, ui: &mut Ui, ctl: &mut Ctl, area: Rect, scroll: f32, section: Section, now: &Settings) -> Option<Settings> {
        let (keys, factory) = (keys(section), Settings::default());
        let changed = differ(keys, now, &factory);
        // Algo tocado después: ya no hay vuelta atrás.
        self.undo = self.undo.take().filter(|(s, _)| *s != section || !changed);
        let id = wid_n("set.reset", section as u64);
        let slot = Rect::new(area.right() - PAD - 180.0, 30.0 - scroll, 180.0, 32.0);
        if changed {
            if link_button(ui, ctl, id, slot, t!("Restablecer", "Reset section")) {
                self.undo = Some((section, now.clone()));
                return Some(take(keys, &factory, now));
            }
        } else if let Some((_, before)) = self.undo.as_ref().filter(|(s, _)| *s == section) {
            if link_button(ui, ctl, id, slot, t!("Deshacer", "Undo reset")) {
                return Some(take(keys, before, now));
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Lo que no es de ninguna sección, o no se restablece.
    const KEPT: [&str; 8] = [
        "settings_version",
        "autostart",
        "autostart_asked",
        "language",
        "language_chosen",
        "lyrics_mode",
        // Conecta otro programa: restablecer no lo desconecta.
        "claude_link",
        "agent_links",
    ];

    #[test]
    fn every_setting_belongs_to_one_section() {
        let json = serde_json::to_value(Settings::default()).unwrap();
        for k in json.as_object().unwrap().keys() {
            let n = Section::ALL.iter().filter(|s| keys(**s).contains(&k.as_str())).count();
            assert_eq!(n, !KEPT.contains(&k.as_str()) as usize, "{k}");
        }
    }
}
