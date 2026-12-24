//! Apartar el notch un momento: con una tecla o un botón del ratón pulsados se
//! queda en una raya que no coge clics, y al soltar vuelve.

use crate::todo::lenient;
use serde::{Deserialize, Serialize};

/// Lo que lo aparta mientras se mantiene pulsado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Trigger {
    #[default]
    Off,
    Shift,
    Ctrl,
    Alt,
    /// Los botones laterales del ratón: "atrás" y "adelante".
    Back,
    Forward,
}

impl Trigger {
    pub const ALL: [Trigger; 6] = [
        Trigger::Off,
        Trigger::Shift,
        Trigger::Ctrl,
        Trigger::Alt,
        Trigger::Back,
        Trigger::Forward,
    ];

    /// El código de la tecla (`VK_SHIFT`…), el que vale para la izquierda y la
    /// derecha.
    pub fn key(self) -> Option<i32> {
        match self {
            Trigger::Shift => Some(0x10),
            Trigger::Ctrl => Some(0x11),
            Trigger::Alt => Some(0x12),
            _ => None,
        }
    }

    /// El número del botón lateral (`XBUTTON1`, `XBUTTON2`).
    pub fn button(self) -> Option<u8> {
        match self {
            Trigger::Back => Some(1),
            Trigger::Forward => Some(2),
            _ => None,
        }
    }
}

/// Dos a la vez: vale cualquiera de ellos.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AsideSettings {
    #[serde(deserialize_with = "lenient")]
    pub first: Trigger,
    #[serde(deserialize_with = "lenient")]
    pub second: Trigger,
}

impl Default for AsideSettings {
    fn default() -> Self {
        Self {
            first: Trigger::Shift,
            second: Trigger::Forward,
        }
    }
}

impl AsideSettings {
    pub fn keys(&self) -> impl Iterator<Item = i32> {
        [self.first, self.second].into_iter().filter_map(Trigger::key)
    }

    /// Un bit por cada botón elegido: 1 atrás, 2 adelante.
    pub fn buttons(&self) -> u8 {
        [self.first, self.second]
            .into_iter()
            .filter_map(Trigger::button)
            .fold(0, |m, b| m | b)
    }
}

/// Si una tecla del gancho de teclado (que distingue la izquierda de la
/// derecha) es `key`.
pub fn same_key(vk: u32, key: i32) -> bool {
    let key = key as u32;
    // VK_LSHIFT, VK_RSHIFT, VK_LCONTROL, VK_RCONTROL, VK_LMENU, VK_RMENU.
    vk == key || (0xA0..=0xA5).contains(&vk) && 0x10 + (vk - 0xA0) / 2 == key
}

/// Dónde está el puntero, y si algo lo impide.
#[derive(Clone, Copy, Debug, Default)]
pub struct Around {
    /// Junto al notch: lejos de él, Mayús es solo escribir en mayúsculas.
    pub near: bool,
    /// Sobre el sitio que ocupa el notch.
    pub over: bool,
    /// Se está escribiendo en él, o arrastrando algo.
    pub busy: bool,
}

#[derive(Debug, Default)]
pub struct Aside {
    /// Lo que está pulsado.
    pub key: bool,
    pub button: bool,
    away: bool,
}

impl Aside {
    pub fn away(&self) -> bool {
        self.away
    }

    /// Hay que seguir mirando el puntero.
    pub fn watching(&self) -> bool {
        self.key || self.button || self.away
    }

    /// `Some` si cambia: `true`, se aparta.
    pub fn step(&mut self, at: Around) -> Option<bool> {
        let held = self.key || self.button;
        let away = if self.away {
            // Soltado con el puntero encima, espera a que se vaya: Mayús+clic
            // no es un clic en un navegador, y así se puede soltar antes.
            held || at.over
        } else {
            !at.busy && (self.button || self.key && at.near)
        };
        (std::mem::replace(&mut self.away, away) != away).then_some(away)
    }
}

/// Qué hacer con un botón lateral del ratón.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    /// No es cosa del notch.
    Pass,
    Down,
    Up,
}

/// `button`, 1 o 2; `wanted`, los elegidos; `over`, con el puntero sobre el
/// notch; `held`, el que se quedó el notch al pulsarlo. El que se queda no
/// llega a la ventana de debajo, ni al soltarlo.
pub fn press(button: u8, down: bool, wanted: u8, over: bool, held: u8) -> Press {
    if down && over && held == 0 && wanted & button != 0 {
        Press::Down
    } else if !down && held == button {
        Press::Up
    } else {
        Press::Pass
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FAR: Around = Around {
        near: false,
        over: false,
        busy: false,
    };
    const NEAR: Around = Around { near: true, ..FAR };
    const OVER: Around = Around { over: true, ..NEAR };

    #[test]
    fn a_key_counts_only_near_the_notch() {
        let mut a = Aside {
            key: true,
            ..Default::default()
        };
        assert_eq!(a.step(FAR), None, "solo escribe en mayúsculas");
        assert!(a.watching());
        assert_eq!(a.step(NEAR), Some(true));
        assert_eq!(a.step(FAR), None, "ya apartado, da igual dónde esté");
        a.key = false;
        assert_eq!(a.step(FAR), Some(false));
        assert!(!a.watching());
    }

    #[test]
    fn let_go_over_it_and_it_waits_for_the_pointer_to_leave() {
        let mut a = Aside {
            key: true,
            ..Default::default()
        };
        assert_eq!(a.step(OVER), Some(true));
        a.key = false;
        assert_eq!(a.step(OVER), None);
        assert!(a.away() && a.watching());
        assert_eq!(a.step(NEAR), Some(false));
    }

    #[test]
    fn not_while_typing_or_dragging_and_either_one_holds_it() {
        let mut a = Aside {
            key: true,
            ..Default::default()
        };
        assert_eq!(a.step(Around { busy: true, ..OVER }), None);
        a.button = true;
        assert_eq!(a.step(FAR), Some(true));
        a.key = false;
        assert_eq!(a.step(FAR), None, "el botón sigue pulsado");
        a.button = false;
        assert_eq!(a.step(FAR), Some(false));
    }

    #[test]
    fn a_side_button_is_the_notchs_only_when_pressed_on_it() {
        assert_eq!(press(1, true, 1, true, 0), Press::Down);
        assert_eq!(press(1, false, 1, false, 1), Press::Up, "se suelta donde sea");
        assert_eq!(press(1, true, 1, false, 0), Press::Pass, "atrás, como siempre");
        assert_eq!(press(1, false, 1, true, 0), Press::Pass, "se pulsó fuera");
        assert_eq!(press(2, true, 1, true, 0), Press::Pass);
        assert_eq!(press(2, true, 3, true, 1), Press::Pass);
        assert_eq!(press(2, false, 3, true, 1), Press::Pass);
    }

    #[test]
    fn left_and_right_are_the_same_key() {
        assert!(same_key(0xA0, 0x10) && same_key(0xA1, 0x10) && same_key(0x10, 0x10));
        assert!(same_key(0xA2, 0x11) && same_key(0xA3, 0x11));
        assert!(same_key(0xA4, 0x12) && same_key(0xA5, 0x12));
        assert!(!same_key(0xA0, 0x11) && !same_key(0x41, 0x10));
    }

    #[test]
    fn shift_and_the_forward_button_by_default() {
        let s: AsideSettings = serde_json::from_str("{}").unwrap();
        assert_eq!(s, AsideSettings::default());
        assert_eq!((s.keys().collect::<Vec<_>>(), s.buttons()), (vec![0x10], 2));
        let s: AsideSettings = serde_json::from_str(r#"{"first":"Plaid","second":"Back"}"#).unwrap();
        assert_eq!((s.first, s.keys().count(), s.buttons()), (Trigger::Off, 0, 1));
    }
}
