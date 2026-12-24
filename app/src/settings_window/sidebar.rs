//! La columna izquierda: los grupos de secciones, que se despliegan.

use super::Section;
use crate::gfx::{TextStyle, Weight};
use crate::ui::{wid_n, CursorKind, Ui};
use notchi_core::geom::{Color, Point, Rect};
use notchi_core::settings_layout::{clamp_scroll, SIDEBAR_TOP, SIDEBAR_W};
use notchi_core::settings_theme::SettingsColors;
use notchi_core::settings_tree::{lay_out, step, Fold};
use notchi_core::t;
use std::sync::atomic::{AtomicU8, Ordering};
use windows::Win32::Foundation::BOOL;
use windows::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_GETCLIENTAREAANIMATION, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS};

/// Los grupos. El nombre y el icono de cada uno son los de su primera
/// sección; con una sola, el grupo es esa sección.
const GROUPS: [&[Section]; 5] = [
    &[Section::General, Section::Display],
    &[Section::Appearance, Section::Mascot],
    &[
        Section::Pages,
        Section::Music,
        Section::Pomodoro,
        Section::Water,
        Section::Todo,
        Section::Devices,
    ],
    &[Section::Notices],
    &[Section::About],
];

/// Los grupos desplegados (un bit cada uno), mientras Notchi siga en marcha:
/// la ventana se rehace cada vez que se abre.
static OPEN: AtomicU8 = AtomicU8::new(1);

/// Dónde está `s`: su grupo y su puesto en él.
fn place(s: Section) -> (usize, usize) {
    GROUPS
        .iter()
        .enumerate()
        .find_map(|(g, group)| group.iter().position(|x| *x == s).map(|i| (g, i)))
        .unwrap_or((0, 0))
}

fn group_title(g: usize) -> &'static str {
    GROUPS[g][0].title()
}

/// Cómo se llama `s` en la lista y en su página. La primera de un grupo no
/// repite el nombre del grupo.
pub fn label(s: Section) -> &'static str {
    match s {
        Section::General => t!("Comportamiento", "Behavior"),
        Section::Appearance => t!("Aspecto", "Look"),
        Section::Pages => t!("Orden y visibilidad", "Order and visibility"),
        s => s.title(),
    }
}

/// El grupo, para encima del título de la primera de su página; None en las
/// demás, y si está sola.
pub fn parent(s: Section) -> Option<&'static str> {
    let (g, i) = place(s);
    (GROUPS[g].len() > 1 && i == 0).then(|| group_title(g))
}

/// Las secciones que comparten página con `s`, por orden.
pub fn page_of(s: Section) -> &'static [Section] {
    GROUPS[place(s).0]
}

fn counts() -> [usize; GROUPS.len()] {
    std::array::from_fn(|g| GROUPS[g].len())
}

pub struct Sidebar {
    folds: [Fold; GROUPS.len()],
    scroll: f32,
    /// Las flechas movieron la elección: que quede a la vista.
    follow: bool,
}

impl Default for Sidebar {
    fn default() -> Self {
        let open = OPEN.load(Ordering::Relaxed);
        Self {
            folds: std::array::from_fn(|g| Fold::still(open & (1 << g) != 0)),
            scroll: 0.0,
            follow: false,
        }
    }
}

impl Sidebar {
    fn set(&mut self, g: usize, open: bool, now: Option<f64>) {
        match now {
            Some(now) => self.folds[g].set(open, now),
            None => self.folds[g] = Fold::still(open),
        }
        let bits = self.folds.iter().enumerate().fold(0, |b, (i, f)| b | (f.is_open() as u8) << i);
        OPEN.store(bits, Ordering::Relaxed);
    }

    /// Flecha arriba o abajo: la sección a la que se pasa.
    pub fn step(&mut self, s: Section, down: bool) -> Section {
        self.follow = true;
        let (g, i) = step(&counts(), &self.folds.map(|f| f.is_open()), place(s), down);
        GROUPS[g][i]
    }

    /// Flecha derecha o izquierda: despliega o recoge el grupo de `s`. Con el
    /// teclado, sin animación.
    pub fn unfold(&mut self, s: Section, open: bool) {
        self.follow = true;
        self.set(place(s).0, open, None);
    }

    /// La elección cambió al desplazar la página: que quede a la vista.
    pub fn keep_in_view(&mut self) {
        self.follow = true;
    }

    /// Dibuja la lista en una ventana de alto `h`, con `section` elegida (y
    /// con el anillo del teclado si `ring`); devuelve a dónde ir si se hizo
    /// clic, aunque sea la elegida.
    pub fn draw(&mut self, ui: &mut Ui, c: &SettingsColors, h: f32, section: Section, ring: bool) -> Option<Section> {
        let mut go = None;
        let now = ui.now;
        let shown = self.folds.map(|f| f.shown(now));
        if self.folds.iter().any(|f| f.moving(now)) {
            ui.request_anim();
        }
        let at = place(section);
        let height = lay_out(&counts(), &shown, 0.0).height;
        let wheel = ui.wheel_in(Rect::new(0.0, 0.0, SIDEBAR_W, h));
        self.scroll = clamp_scroll(self.scroll - wheel * super::WHEEL_STEP, height, h);
        if std::mem::take(&mut self.follow) {
            if let Some(r) = lay_out(&counts(), &shown, self.scroll).row_of(at) {
                let over = (r.bottom() - (h - 12.0)).max(0.0) - (SIDEBAR_TOP + 4.0 - r.y).max(0.0);
                self.scroll = clamp_scroll(self.scroll + over, height, h);
            }
        }
        let tree = lay_out(&counts(), &shown, self.scroll);
        // Por encima queda el título, que no se desplaza.
        let list = Rect::new(0.0, SIDEBAR_TOP - 4.0, SIDEBAR_W, (h - SIDEBAR_TOP + 4.0).max(0.0));
        ui.c.clip(list);
        for (g, window) in tree.windows.iter().enumerate().filter(|(_, w)| w.h > 0.0) {
            // La línea que une las secciones con su grupo.
            let x = window.x + 22.0;
            ui.c.fill_rect(Rect::new(x - 0.5, window.y, 1.0, (window.h - 6.0).max(0.0)), c.border);
            ui.c.clip(*window);
            for row in tree.rows.iter().filter(|r| r.group == g) {
                let Some(i) = row.child else { continue };
                let s = GROUPS[g][i];
                // A medio desplegar aún no se puede pulsar.
                let ready = shown[g] >= 1.0 && row.rect.bottom() > list.y;
                let id = wid_n("set.sec", s as u64);
                let resp = ready.then(|| ui.interact(id, row.rect, CursorKind::Hand));
                mark(ui, c, row.rect, s == section, resp.is_some_and(|r| r.hovered));
                let ink = if s == section { c.text } else { c.text2 };
                text(ui, label(s), row.rect, 12.0, 8.0, 13.0, ink);
                if resp.is_some_and(|r| r.clicked) {
                    go = Some(s);
                }
            }
            ui.c.unclip();
        }
        for row in tree.rows.iter().filter(|r| r.child.is_none()) {
            let (g, r) = (row.group, row.rect);
            let sections = GROUPS[g];
            let resp = (r.bottom() > list.y).then(|| ui.interact(wid_n("set.group", g as u64), r, CursorKind::Hand));
            let open = self.folds[g].is_open();
            // Recogido, el grupo lleva la marca de su sección elegida.
            let selected = at.0 == g && (sections.len() == 1 || !open);
            mark(ui, c, r, selected, resp.is_some_and(|r| r.hovered));
            ui.c.icon(sections[0].icon(), Rect::new(r.x + 14.0, r.center().y - 8.0, 16.0, 16.0), c.text);
            let more = sections.len() > 1;
            text(ui, group_title(g), r, 44.0, if more { 32.0 } else { 4.0 }, 14.0, c.text);
            if more {
                chevron(ui, Point::new(r.right() - 18.0, r.center().y), shown[g], c.text2);
            }
            if resp.is_some_and(|r| r.clicked) {
                // En otra página, primero se va a ella; en esta, se recoge.
                let elsewhere = at.0 != g;
                if more && !(elsewhere && open) {
                    self.set(g, !open, animations().then_some(now));
                    ui.request_anim();
                }
                if elsewhere {
                    go = Some(sections[0]);
                }
            }
        }
        if ring {
            if let Some(r) = tree.row_of(at) {
                ui.c.stroke_rrect(r.inset(-1.0, -1.0), 5.0, c.text, 2.0);
            }
        }
        ui.c.unclip();
        go
    }
}

/// El fondo de una fila: la elegida, resaltada y con la raya de énfasis.
fn mark(ui: &mut Ui, c: &SettingsColors, r: Rect, selected: bool, hovered: bool) {
    if selected {
        ui.c.fill_rrect(r, 4.0, c.hover);
        ui.c.fill_rrect(r, 4.0, c.hover);
        ui.c.fill_rrect(Rect::new(r.x, r.center().y - 8.0, 3.0, 16.0), 1.5, c.selected);
    } else if hovered {
        ui.c.fill_rrect(r, 4.0, c.hover);
    }
}

fn text(ui: &mut Ui, s: &str, r: Rect, left: f32, right: f32, size: f32, ink: Color) {
    let st = TextStyle::new(size).weight(Weight::Regular).color(ink);
    ui.c.text(s, Rect::new(r.x + left, r.y, r.w - left - right, r.h), &st);
}

/// La flecha del grupo: a la derecha recogido, hacia abajo desplegado.
fn chevron(ui: &mut Ui, at: Point, open: f32, ink: Color) {
    let (sin, cos) = (open * std::f32::consts::FRAC_PI_2).sin_cos();
    let p = |x: f32, y: f32| Point::new(at.x + x * cos - y * sin, at.y + x * sin + y * cos);
    ui.c.line(p(-2.0, -4.0), p(2.0, 0.0), ink, 1.4);
    ui.c.line(p(2.0, 0.0), p(-2.0, 4.0), ink, 1.4);
}

/// "Efectos de animación" de Windows.
pub fn animations() -> bool {
    let mut on = BOOL(1);
    unsafe {
        let _ = SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some(&mut on as *mut BOOL as *mut core::ffi::c_void),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        );
    }
    on.as_bool()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_section_is_in_one_group() {
        for s in Section::ALL {
            let n = GROUPS.iter().flat_map(|g| g.iter()).filter(|x| **x == s).count();
            assert_eq!(n, 1, "{s:?}");
        }
        assert_eq!(counts().iter().sum::<usize>(), Section::ALL.len());
    }

    #[test]
    fn labels_do_not_repeat() {
        let _en = notchi_core::i18n::scoped(notchi_core::i18n::Lang::En);
        for (i, a) in Section::ALL.iter().enumerate() {
            assert_ne!(Some(label(*a)), parent(*a), "{a:?}");
            for b in &Section::ALL[i + 1..] {
                assert_ne!(label(*a), label(*b));
            }
        }
        assert_eq!(parent(Section::Pages), Some("Pages"));
        assert_eq!(parent(Section::Water), None, "ya lo dice la primera");
        assert!(page_of(Section::Water).contains(&Section::Pages));
        assert_eq!(parent(Section::About), None);
    }
}
