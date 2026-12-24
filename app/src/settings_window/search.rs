//! El buscador de la ventana de ajustes: un campo sobre la lista de
//! secciones y, mientras hay algo escrito, las filas que responden.
//!
//! No hay una lista aparte de los ajustes: al buscar, cada sección se dibuja
//! una vez sin que se vea y sus filas se apuntan (`note`).

use super::controls::Ctl;
use super::{sections, Section, SIDEBAR_W};
use crate::gfx::TextStyle;
use crate::ui::{wid, wid_n, CursorKind, FieldEdit, FieldLook, Input, Ui, WidgetId};
use crate::window::Display;
use notchi_core::geom::{Point, Rect};
use notchi_core::settings::Settings;
use notchi_core::settings_layout::{clamp_scroll, SIDEBAR_TOP};
use notchi_core::settings_search::rank;
use notchi_core::settings_theme::SettingsColors;
use notchi_core::textedit::TextEdit;
use notchi_core::{t, tf};
use std::cell::RefCell;

/// Lo más largo que se puede buscar.
const MAX_CHARS: usize = 40;
/// Alto de un resultado, con su hueco.
const ITEM_H: f32 = 46.0;
/// Lo que se queda marcada la fila encontrada, contando lo que la página
/// tarda en llegar, y lo que tarda en irse (s).
const LIT_S: f64 = 1.5;
const LIT_OUT_S: f64 = 0.4;

struct Noted {
    title: String,
    detail: String,
    rect: Rect,
}

thread_local! {
    static NOTED: RefCell<Option<Vec<Noted>>> = const { RefCell::new(None) };
}

/// Una fila (o un rótulo) que se está dibujando. Solo se apunta al buscar.
pub fn note(title: &str, detail: Option<&str>, rect: Rect) {
    NOTED.with_borrow_mut(|n| {
        if let Some(n) = n {
            n.push(Noted {
                title: title.to_string(),
                detail: detail.unwrap_or_default().to_string(),
                rect,
            });
        }
    });
}

/// Un resultado: dónde está y el alto de su sección.
struct Found {
    section: Section,
    title: String,
    rect: Rect,
    content_h: f32,
}

/// Lo que hace falta para dibujar las secciones.
pub struct Page<'a> {
    pub size: (f32, f32),
    pub settings: &'a Settings,
    pub displays: &'a [Display],
    pub devices: &'a [notchi_core::devices::Device],
}

/// A dónde ir: la sección, y cuánto más abajo de su título.
pub struct Jump {
    pub section: Section,
    pub scroll: f32,
}

#[derive(Default)]
pub struct Search {
    text: String,
    /// Lo que se buscó la última vez, y lo que se encontró, por orden.
    asked: String,
    found: Vec<Found>,
    /// El resultado señalado con las flechas.
    cursor: usize,
    /// Enter: ir al señalado al pintar.
    go: bool,
    /// La fila encontrada (en su sección) y desde cuándo se marca.
    lit: Option<(Section, Rect, f64)>,
}

fn field() -> WidgetId {
    wid("set.search")
}

impl Search {
    /// Si la lista de secciones deja su sitio a los resultados.
    pub fn active(&self) -> bool {
        !self.text.trim().is_empty()
    }

    pub fn focused(&self, input: &Input) -> bool {
        input.focused == Some(field())
    }

    /// Ctrl+F: el teclado, al campo, con lo escrito seleccionado.
    pub fn focus(&self, input: &mut Input) {
        let mut edit = TextEdit::new(&self.text, MAX_CHARS);
        edit.select_all();
        input.focused = Some(field());
        input.edit = Some(FieldEdit {
            id: field(),
            edit,
            scroll: 0.0,
            measures: Default::default(),
        });
    }

    pub fn clear(&mut self) {
        self.text.clear();
    }

    /// Arriba o abajo entre los resultados.
    pub fn step(&mut self, down: bool) {
        let n = self.found.len().max(1);
        self.cursor = if down { (self.cursor + 1) % n } else { (self.cursor + n - 1) % n };
    }

    pub fn open(&mut self) {
        self.go = true;
    }

    /// Dibuja el campo y los resultados, encima de la lista de secciones.
    pub fn draw(&mut self, ui: &mut Ui, c: &'static SettingsColors, page: &Page) -> Option<Jump> {
        self.draw_field(ui, c);
        if self.text != self.asked {
            self.asked = self.text.clone();
            self.cursor = 0;
            self.look(ui, c, page);
        }
        let go = std::mem::take(&mut self.go);
        if !self.active() {
            return None;
        }
        let list = Rect::new(0.0, SIDEBAR_TOP - 6.0, SIDEBAR_W, (page.size.1 - SIDEBAR_TOP + 6.0).max(0.0));
        ui.interact(wid("set.search.list"), list, CursorKind::Arrow);
        ui.c.fill_rect(list, c.window);
        if self.found.is_empty() {
            let st = TextStyle::new(13.0).color(c.text2).wrap().top();
            let text = tf!("Nada con «{}»", "Nothing for \"{}\"", self.text.trim());
            ui.c.text(&text, Rect::new(22.0, SIDEBAR_TOP + 4.0, SIDEBAR_W - 44.0, 60.0), &st);
            return None;
        }
        let fits = (((page.size.1 - SIDEBAR_TOP - 28.0) / ITEM_H) as usize).max(1);
        // Con las flechas, la lista sigue al señalado.
        let first = (self.cursor + 1).saturating_sub(fits);
        let mut chosen = go.then_some(self.cursor);
        for (k, (i, f)) in self.found.iter().enumerate().skip(first).take(fits).enumerate() {
            let r = Rect::new(12.0, SIDEBAR_TOP + k as f32 * ITEM_H, SIDEBAR_W - 24.0, ITEM_H - 2.0);
            let resp = ui.interact(wid_n("set.search.item", i as u64), r, CursorKind::Hand);
            if i == self.cursor {
                ui.c.fill_rrect(r, 4.0, c.hover);
                ui.c.fill_rrect(r, 4.0, c.hover);
                ui.c.fill_rrect(Rect::new(r.x, r.center().y - 8.0, 3.0, 16.0), 1.5, c.selected);
            } else if resp.hovered {
                ui.c.fill_rrect(r, 4.0, c.hover);
            }
            let line = |y: f32, h: f32| Rect::new(r.x + 12.0, r.y + y, r.w - 20.0, h);
            ui.c.text(&f.title, line(5.0, 18.0), &TextStyle::new(13.0).color(c.text));
            // La sección misma no tiene una fila que marcar.
            let place = if f.rect.h > 0.0 {
                f.section.title()
            } else {
                t!("Toda la sección", "Whole section")
            };
            ui.c.text(place, line(23.0, 16.0), &TextStyle::new(11.0).color(c.text2));
            if resp.clicked {
                chosen = Some(i);
            }
        }
        let more = self.found.len().saturating_sub(first + fits);
        if more > 0 {
            let r = Rect::new(24.0, SIDEBAR_TOP + fits as f32 * ITEM_H, SIDEBAR_W - 36.0, 20.0);
            ui.c.text(&tf!("{} más", "{} more", more), r, &TextStyle::new(11.0).color(c.text2));
        }
        let i = chosen?;
        self.cursor = i;
        let (section, title) = self.found.get(i).map(|f| (f.section, f.title.clone()))?;
        // Los ajustes pudieron cambiar desde que se buscó: la fila, donde esté.
        self.look(ui, c, page);
        let f = self.found.iter().find(|f| f.section == section && f.title == title)?;
        self.lit = (f.rect.h > 0.0).then_some((section, f.rect, ui.now));
        ui.request_repaint();
        Some(Jump {
            section,
            scroll: clamp_scroll(f.rect.y - page.size.1 * 0.3, f.content_h, page.size.1),
        })
    }

    fn draw_field(&mut self, ui: &mut Ui, c: &SettingsColors) {
        let r = Rect::new(12.0, 54.0, SIDEBAR_W - 24.0, 30.0);
        let look = FieldLook {
            bg: c.hover,
            hover: c.hover,
            focus: c.card,
            border: c.selected,
            text: c.text,
            faint: c.text2,
            selection: c.selected.with_alpha(0.3),
            caret: c.text,
        };
        let hint = t!("Buscar", "Search");
        ui.text_field_with(field(), r, &mut self.text, hint, MAX_CHARS, &look);
        let at = Point::new(r.right() - 16.0, r.center().y);
        if self.text.is_empty() {
            ui.c.stroke_circle(Point::new(at.x - 1.0, at.y - 1.0), 5.0, c.text2, 1.3);
            ui.c.line(Point::new(at.x + 2.8, at.y + 2.8), Point::new(at.x + 5.6, at.y + 5.6), c.text2, 1.3);
            return;
        }
        // La cruz que lo vacía.
        let x = Rect::from_center(at, 22.0, 22.0);
        let resp = ui.interact(wid("set.search.clear"), x, CursorKind::Hand);
        let ink = if resp.hovered { c.text } else { c.text2 };
        for d in [-3.5, 3.5] {
            ui.c.line(Point::new(at.x - 3.5, at.y - d), Point::new(at.x + 3.5, at.y + d), ink, 1.4);
        }
        if resp.clicked {
            self.text.clear();
            ui.input.focused = None;
            ui.input.edit = None;
            ui.request_repaint();
        }
    }

    /// Dibuja todas las secciones donde no se ven, con un ratón y un teclado
    /// aparte, y se queda con las filas que responden.
    fn look(&mut self, ui: &mut Ui, c: &'static SettingsColors, page: &Page) {
        self.found.clear();
        if !self.active() {
            return;
        }
        let area = Rect::new(SIDEBAR_W, 0.0, page.size.0 - SIDEBAR_W, page.size.1);
        let mut found = Vec::new();
        ui.c.clip(Rect::new(0.0, 0.0, 0.0, 0.0));
        for section in Section::ALL {
            let (mut input, mut hits) = (Input::default(), Vec::new());
            let mut apart = Ui::new(ui.c, &mut input, &mut hits, ui.now);
            let mut ctl = Ctl::default();
            ctl.begin(c, ui.now, page.size);
            NOTED.set(Some(Vec::new()));
            let (_, content_h) = sections::draw(&mut apart, &mut ctl, area, 0.0, section, page.settings, page.displays, page.devices);
            let noted = NOTED.take().unwrap_or_default();
            // La sección misma, y sus filas.
            let whole = Noted {
                title: section.title().to_string(),
                detail: String::new(),
                rect: Rect::new(area.x, 0.0, 0.0, 0.0),
            };
            let from = found.len();
            for n in std::iter::once(whole).chain(noted) {
                let Some(rank) = rank(&self.asked, &n.title, &n.detail, section.title()) else {
                    continue;
                };
                if found[from..].iter().any(|(_, f): &(u32, Found)| f.title == n.title) {
                    continue;
                }
                let (title, rect) = (n.title, n.rect);
                found.push((
                    rank,
                    Found {
                        section,
                        title,
                        rect,
                        content_h,
                    },
                ));
            }
        }
        ui.c.unclip();
        // Estable: a igual rango, el orden de las secciones.
        found.sort_by_key(|(rank, _)| *rank);
        self.found = found.into_iter().map(|(_, f)| f).collect();
        self.cursor = self.cursor.min(self.found.len().saturating_sub(1));
    }

    /// La marca de la fila encontrada; `scroll` dice cuánto se ha desplazado
    /// su sección, si está en la página.
    pub fn draw_lit(&mut self, ui: &mut Ui, c: &SettingsColors, scroll: impl FnOnce(Section) -> Option<f32>) {
        let Some((at, r, t0)) = self.lit else { return };
        let left = 1.0 - ((ui.now - t0 - LIT_S) / LIT_OUT_S).clamp(0.0, 1.0) as f32;
        let Some(scroll) = scroll(at).filter(|_| left > 0.0) else {
            self.lit = None;
            return;
        };
        let r = r.offset(0.0, -scroll);
        ui.c.fill_rrect(r, 8.0, c.selected.with_alpha(0.12 * left));
        ui.c.stroke_rrect(r, 8.0, c.selected.with_alpha(left), 2.0);
        ui.request_anim();
    }
}
