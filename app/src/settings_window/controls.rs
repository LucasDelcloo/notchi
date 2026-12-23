//! Los controles de la ventana de Configuración (spec de ajustes, 5.2; D107),
//! con la forma de los de Rusty Files y Windows 11 (D145) y sobre el mismo
//! `Ui` que el notch: interruptor, deslizador, lista desplegable, contador
//! (− y +), botón, fila y tarjeta.
//!
//! `Ctl` es lo que sobrevive entre fotogramas: el control con el foco del
//! teclado (su orden de dibujo), la tecla que le toca, las animaciones y la
//! lista desplegada. Cada control enfocable pide su turno con `focus`; el
//! anillo azul y la lista se pintan al final (`finish`), encima de todo.

use crate::gfx::{scale_about, TextStyle};
use crate::icons::Icon;
use crate::ui::{wid_n, CursorKind, Ui, WidgetId};
use notchi_core::fade::{Fade, SWITCH_S};
use notchi_core::geom::{lerp, Color, Point, Rect};
use notchi_core::i18n::Text;
use notchi_core::settings_layout::{list_move, step_value, ListMove};
use notchi_core::settings_theme::SettingsColors;
use std::collections::HashMap;

/// Lo que tarda una lista en desplegarse y en irse (s). Se va antes: ya se
/// ha elegido.
const MENU_IN_S: f64 = 0.15;
const MENU_OUT_S: f64 = 0.10;
/// El tamaño desde el que se despliega.
const MENU_FROM: f32 = 0.96;
/// Mantener pulsado − o +: espera antes de repetir y ritmo de repetición (s).
const HOLD_DELAY: f64 = 0.45;
const HOLD_EVERY: f64 = 0.08;
/// Alto de cada opción de una lista desplegada.
const MENU_ITEM_H: f32 = 32.0;
/// Radio de los botones y las listas (Fluent).
const BTN_R: f32 = 4.0;
/// Alto de los botones, las listas y el contador.
const BTN_H: f32 = 32.0;
/// Lo que dice el interruptor a su izquierda.
const ON: Text = Text::new("Activado", "On");
const OFF: Text = Text::new("Desactivado", "Off");
/// Ancho que reserva el texto del interruptor.
pub const SWITCH_LABEL_W: f32 = 84.0;

/// Una tecla para el control con el foco (D107): Espacio o Enter lo
/// activan; las flechas lo mueven (deslizador, segmentos, listas, contador).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CtlKey {
    Activate,
    Prev,
    Next,
}

/// Una lista desplegada: la de qué control, dónde está su botón, sus
/// opciones y la elegida.
struct Popup {
    id: WidgetId,
    anchor: Rect,
    labels: Vec<String>,
    selected: usize,
}

/// Dónde va la lista desplegada desde `anchor`, de `n` opciones, en una
/// ventana de `size`: debajo de su botón si cabe; si no, encima.
fn menu_rect(anchor: Rect, n: usize, size: (f32, f32)) -> Rect {
    let w = anchor.w.max(160.0);
    let h = n as f32 * MENU_ITEM_H + 8.0;
    let x = (anchor.right() - w).clamp(8.0, (size.0 - w - 8.0).max(8.0));
    let below = anchor.bottom() + 4.0;
    let y = if below + h <= size.1 - 8.0 {
        below
    } else {
        (anchor.y - 4.0 - h).max(8.0)
    };
    Rect::new(x, y, w, h)
}

#[derive(Default)]
pub struct Ctl {
    /// El control con el foco del teclado, por su orden en el fotograma.
    pub focus: Option<usize>,
    /// Cuántos controles enfocables tuvo el último fotograma.
    pub count: usize,
    /// La tecla pendiente para el control con el foco.
    pub key: Option<CtlKey>,
    /// Dónde quedó el control con el foco (para desplazar el panel hasta él).
    pub focus_rect: Option<Rect>,
    counter: usize,
    ring: Option<(Rect, f32)>,
    /// Posición animada (0 a 1) de cada interruptor.
    anim: HashMap<WidgetId, Fade>,
    now: f64,
    /// La lista abierta este fotograma y la que se pinta al final.
    open: Option<WidgetId>,
    popup: Option<Popup>,
    /// Cuánto se ha desplegado la lista abierta (0 a 1).
    unfold: Option<Fade>,
    /// La lista que se acaba de cerrar con el ratón, mientras se va.
    leaving: Option<(Popup, Fade)>,
    /// La opción señalada de la lista abierta (con el ratón o el teclado),
    /// de cuántas, y dónde estaba el ratón: solo señala si se mueve.
    cursor: usize,
    options: usize,
    menu_mouse: Option<Point>,
    /// La opción elegida en la lista, que su control recoge en el siguiente.
    picked: Option<(WidgetId, usize)>,
    /// El − o + que se mantiene pulsado y cuándo vuelve a contar.
    hold: Option<(WidgetId, f64)>,
    size: (f32, f32),
    colors: Option<&'static SettingsColors>,
    /// Unos ajustes provisionales de este fotograma (un deslizador del
    /// cristal arrastrándose): la app dibuja el notch con ellos sin guardar
    /// (D133).
    pub preview: Option<notchi_core::settings::Settings>,
}

impl Ctl {
    /// Al empezar cada fotograma: los colores, la hora y el tamaño de la ventana.
    pub fn begin(&mut self, colors: &'static SettingsColors, now: f64, size: (f32, f32)) {
        self.colors = Some(colors);
        self.now = now;
        self.size = size;
        self.counter = 0;
        self.ring = None;
        self.focus_rect = None;
        self.popup = None;
        self.preview = None;
    }

    pub fn c(&self) -> &'static SettingsColors {
        self.colors.unwrap_or(&notchi_core::settings_theme::LIGHT)
    }

    /// Tab o Mayús+Tab: el foco pasa al siguiente control (o al anterior).
    pub fn move_focus(&mut self, back: bool) {
        self.focus = notchi_core::settings_layout::next_focus(self.focus, self.count, back);
        self.close_menu();
    }

    /// Si hay una lista abierta (Escape la cierra antes que la ventana).
    pub fn menu_open(&self) -> bool {
        self.open.is_some()
    }

    /// Cierra la lista en el acto: con el teclado, o porque lo de debajo
    /// cambia.
    pub fn close_menu(&mut self) {
        self.open = None;
        self.leaving = None;
    }

    /// El teclado señala otra opción de la lista abierta.
    pub fn menu_move(&mut self, m: ListMove) {
        self.cursor = list_move(self.cursor, self.options, m);
    }

    /// El teclado elige la opción señalada.
    pub fn menu_pick(&mut self) {
        if let Some(id) = self.open {
            self.picked = Some((id, self.cursor));
            self.close_menu();
        }
    }

    /// Abre la lista de `id`, con `selected` señalada. Con el ratón se
    /// despliega; con el teclado aparece en el acto.
    fn open_menu(&mut self, ui: &mut Ui, id: WidgetId, selected: usize, by_key: bool) {
        self.close_menu();
        self.open = Some(id);
        self.cursor = selected;
        self.menu_mouse = ui.input.mouse;
        let mut unfold = Fade::still(if by_key { 1.0 } else { 0.0 });
        unfold.aim(1.0, MENU_IN_S, self.now);
        self.unfold = Some(unfold);
        ui.request_repaint();
    }

    /// La lista `p` se cierra con el ratón: se va en un momento.
    fn dismiss(&mut self, ui: &mut Ui, p: Popup) {
        let mut fade = Fade::still(self.unfold.map_or(1.0, |f| f.at(self.now)));
        fade.aim(0.0, MENU_OUT_S, self.now);
        self.open = None;
        self.leaving = Some((p, fade));
        ui.request_repaint();
    }

    /// El turno de un control enfocable: si tiene el foco, deja su anillo
    /// para el final y devuelve la tecla que le toca.
    fn focus(&mut self, r: Rect, radius: f32) -> (bool, Option<CtlKey>) {
        let i = self.counter;
        self.counter += 1;
        if self.focus != Some(i) {
            return (false, None);
        }
        self.ring = Some((r, radius));
        self.focus_rect = Some(r);
        (true, self.key.take())
    }

    /// Lleva la animación de `id` hacia `target` y devuelve dónde está.
    fn slide(&mut self, ui: &mut Ui, id: WidgetId, target: f32) -> f32 {
        let fade = self.anim.entry(id).or_insert(Fade::still(target));
        fade.aim(target, SWITCH_S, self.now);
        if !fade.done(self.now) {
            ui.request_anim();
        }
        fade.at(self.now)
    }

    /// Al terminar el fotograma: el anillo del foco y la lista desplegada,
    /// encima de todo lo demás.
    pub fn finish(&mut self, ui: &mut Ui) {
        self.count = self.counter;
        self.key = None;
        if self.focus.is_some_and(|f| f >= self.count) {
            self.focus = None;
        }
        let c = self.c();
        if let Some((r, radius)) = self.ring {
            // El anillo de foco de Fluent: una raya del color del texto.
            ui.c.stroke_rrect(r.inset(-3.0, -3.0), radius + 3.0, c.text, 2.0);
        }
        if let Some((p, fade)) = self.leaving.take() {
            if !fade.done(self.now) {
                self.draw_menu(ui, &p, fade.at(self.now));
                ui.request_anim();
                self.leaving = Some((p, fade));
            }
        }
        if let Some(p) = self.popup.take() {
            self.menu(ui, p);
        }
    }

    /// La lista abierta: el ratón señala y elige, y un clic fuera la cierra
    /// sin tocar lo de debajo.
    fn menu(&mut self, ui: &mut Ui, p: Popup) {
        self.options = p.labels.len();
        let all = Rect::new(0.0, 0.0, self.size.0, self.size.1);
        if ui.interact(wid_n("set.menu.out", p.id), all, CursorKind::Arrow).clicked {
            return self.dismiss(ui, p);
        }
        let menu = menu_rect(p.anchor, p.labels.len(), self.size);
        let moved = self.menu_mouse != ui.input.mouse;
        self.menu_mouse = ui.input.mouse;
        for i in 0..p.labels.len() {
            let resp = ui.interact(wid_n("set.menu.item", p.id ^ i as u64), menu_item(menu, i), CursorKind::Hand);
            if resp.hovered && moved {
                self.cursor = i;
            }
            if resp.clicked {
                self.picked = Some((p.id, i));
                return self.dismiss(ui, p);
            }
        }
        let unfold = self.unfold.unwrap_or(Fade::still(1.0));
        if !unfold.done(self.now) {
            ui.request_anim();
        }
        self.draw_menu(ui, &p, unfold.at(self.now));
    }

    /// Pinta la lista `p`, desplegada hasta `shown` (0 a 1): crece desde su
    /// botón mientras aparece.
    fn draw_menu(&self, ui: &mut Ui, p: &Popup, shown: f32) {
        let menu = menu_rect(p.anchor, p.labels.len(), self.size);
        if shown >= 1.0 {
            return self.menu_face(ui, p, menu);
        }
        let near = if menu.y >= p.anchor.y { menu.y } else { menu.bottom() };
        let from = Point::new(p.anchor.center().x, near);
        let bounds = menu.inset(-4.0, -8.0);
        let (hits, now) = (&mut Vec::new(), ui.now);
        let input = &mut *ui.input;
        ui.c.layered(bounds, shown, scale_about(from, lerp(MENU_FROM, 1.0, shown)), |canvas| {
            self.menu_face(&mut Ui::new(canvas, input, hits, now), p, menu);
        });
    }

    fn menu_face(&self, ui: &mut Ui, p: &Popup, menu: Rect) {
        let c = self.c();
        ui.c.fill_rrect(menu.offset(0.0, 4.0).inset(-2.0, -2.0), 10.0, Color::rgba(0.0, 0.0, 0.0, 0.18));
        ui.c.fill_rrect(menu, 8.0, c.segment);
        ui.c.stroke_rrect(menu, 8.0, c.border, 1.0);
        for (i, label) in p.labels.iter().enumerate() {
            let r = menu_item(menu, i);
            if i == self.cursor {
                ui.c.fill_rrect(r, BTN_R, c.hover);
            }
            // La elegida, con la raya de énfasis de Fluent.
            if i == p.selected {
                ui.c.fill_rrect(Rect::new(r.x, r.center().y - 8.0, 3.0, 16.0), 1.5, c.selected);
            }
            ui.c.text(
                label,
                Rect::new(r.x + 14.0, r.y, r.w - 20.0, r.h),
                &TextStyle::new(14.0).color(c.text),
            );
        }
    }
}

/// El hueco de la opción `i` en la lista `menu`.
fn menu_item(menu: Rect, i: usize) -> Rect {
    Rect::new(menu.x + 4.0, menu.y + 4.0 + i as f32 * MENU_ITEM_H, menu.w - 8.0, MENU_ITEM_H)
}

/// Un grupo de tarjetas: cada fila es su tarjeta, con el fondo y el borde
/// de las de Rusty Files (D145). `_r` es la caja del grupo.
pub fn card(ui: &mut Ui, _r: Rect, rows: &[Rect], c: &SettingsColors) {
    for row in rows {
        card_box(ui, *row, c);
    }
}

/// Una tarjeta suelta: fondo y borde de 1 dp.
pub fn card_box(ui: &mut Ui, r: Rect, c: &SettingsColors) {
    let radius = notchi_core::settings_layout::CARD_R;
    ui.c.fill_rrect(r, radius, c.card);
    ui.c.stroke_rrect(r.inset(0.5, 0.5), radius - 0.5, c.border, 1.0);
}

/// Una fila: icono monocromo (opcional; su color ya no se usa, D145),
/// título y una línea de explicación debajo. Devuelve el hueco de la
/// derecha, de `ctl_w` de ancho, donde va su control; el texto ocupa el
/// resto.
pub fn row(ui: &mut Ui, r: Rect, icon: Option<(Icon, Color)>, title: &str, subtitle: Option<&str>, ctl_w: f32, c: &SettingsColors) -> Rect {
    let mut x = r.x + 18.0;
    if let Some((ico, _)) = icon {
        ui.c.icon(ico, Rect::new(x, r.center().y - 9.0, 18.0, 18.0), c.text);
        x += 18.0 + 16.0;
    }
    let right_w = ctl_w.min(r.w * 0.6);
    let text_w = (r.right() - right_w - 36.0 - x).max(40.0);
    let title_st = TextStyle::new(14.0).color(c.text);
    match subtitle {
        Some(sub) => {
            ui.c.text(title, Rect::new(x, r.y + 12.0, text_w, 20.0), &title_st);
            ui.c.text(sub, Rect::new(x, r.y + 33.0, text_w, 18.0), &TextStyle::new(12.0).color(c.text2));
        }
        None => ui.c.text(title, Rect::new(x, r.y, text_w, r.h), &title_st),
    }
    Rect::new(r.right() - right_w - 18.0, r.y, right_w, r.h)
}

/// El interruptor de Fluent (40 × 20), pegado a la derecha de `slot`, con
/// "Activado" o "Desactivado" a su izquierda, como en Rusty Files. Devuelve
/// el valor nuevo al pulsarlo; la bola se desliza y frena al llegar.
pub fn toggle_switch(ui: &mut Ui, ctl: &mut Ctl, id: WidgetId, slot: Rect, on: bool) -> Option<bool> {
    let c = ctl.c();
    let r = Rect::new(slot.right() - 40.0, slot.center().y - 10.0, 40.0, 20.0);
    let label = Rect::new(r.x - 12.0 - SWITCH_LABEL_W, slot.y, SWITCH_LABEL_W, slot.h);
    // El texto también lo cambia, como en Windows.
    let resp = ui.interact(id, Rect::new(label.x, r.y - 6.0, r.right() - label.x, r.h + 12.0), CursorKind::Hand);
    let (_, key) = ctl.focus(r, r.h / 2.0);
    let flipped = resp.clicked || key == Some(CtlKey::Activate);
    let target = if on != flipped { 1.0 } else { 0.0 };
    let t = ctl.slide(ui, id, target);
    let shown_on = on != flipped;
    ui.c.text(
        if shown_on { &ON } else { &OFF },
        label,
        &TextStyle::new(14.0).color(c.text2).right(),
    );
    if t > 0.0 {
        ui.c.fill_rrect(r, r.h / 2.0, c.on.with_alpha(t));
    }
    if t < 1.0 {
        let hover = if resp.hovered { c.hover } else { Color::rgba(0.0, 0.0, 0.0, 0.0) };
        ui.c.fill_rrect(r, r.h / 2.0, hover);
        ui.c.stroke_rrect(r.inset(0.5, 0.5), r.h / 2.0 - 0.5, c.off.with_alpha(1.0 - t), 1.0);
    }
    let d = if resp.hovered { 14.0 } else { 12.0 };
    let kx = r.x + 4.0 + d / 2.0 + t * (r.w - 8.0 - d);
    let knob = Color::lerp(c.off, c.accent_text, t);
    ui.c.fill_circle(Point::new(kx, r.center().y), d / 2.0, knob);
    flipped.then_some(!on)
}

/// Un deslizador de `min` a `max` en pasos de `step` (`range`). Mientras se arrastra
/// enseña el valor bajo el ratón; lo devuelve al soltar (o con las flechas).
pub fn slider(ui: &mut Ui, ctl: &mut Ctl, id: WidgetId, slot: Rect, value: f32, range: (f32, f32, f32)) -> Option<f32> {
    slider_live(ui, ctl, id, slot, value, range).done
}

/// Lo que da un deslizador en un fotograma: el valor provisional mientras se
/// arrastra (para la vista en directo del cristal, D133) y el que se entrega
/// al soltar o con las flechas, si cambió.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SliderOut {
    pub held: Option<f32>,
    pub done: Option<f32>,
}

/// `held`: bajo el ratón pulsado; `released`: donde se soltó; `keyed`: con
/// las flechas. Soltar acaba la vista previa; lo que no cambia `value` no se
/// entrega.
fn drag_outcome(held: Option<f32>, released: Option<f32>, keyed: Option<f32>, value: f32) -> SliderOut {
    SliderOut {
        held: held.filter(|_| released.is_none()),
        done: released.or(keyed).filter(|v| (v - value).abs() > f32::EPSILON),
    }
}

/// Como [`slider`], y además el valor mientras se arrastra.
pub fn slider_live(ui: &mut Ui, ctl: &mut Ctl, id: WidgetId, slot: Rect, value: f32, range: (f32, f32, f32)) -> SliderOut {
    let (min, max, step) = range;
    let c = ctl.c();
    let track = Rect::new(slot.x + 12.0, slot.center().y - 2.0, slot.w - 24.0, 4.0);
    let hit = Rect::new(slot.x, slot.center().y - 14.0, slot.w, 28.0);
    let resp = ui.interact(id, hit, CursorKind::Hand);
    let (_, key) = ctl.focus(hit, 14.0);
    let snap = |v: f32| (((v - min) / step).round() * step + min).clamp(min, max);
    let at = |x: f32| snap(min + ((x - track.x) / track.w.max(1.0)).clamp(0.0, 1.0) * (max - min));
    let held = if resp.pressed { ui.input.mouse.map(|m| at(m.x)) } else { None };
    let released = ui.input.released.filter(|(rid, _)| *rid == id).map(|(_, p)| at(p.x));
    let keyed = match key {
        Some(CtlKey::Prev) => Some(snap(value - step)),
        Some(CtlKey::Next) => Some(snap(value + step)),
        _ => None,
    };
    let shown = held.or(released).or(keyed).unwrap_or(value);
    let f = if max > min { (shown - min) / (max - min) } else { 0.0 };
    // El deslizador de Fluent: pista de 4 dp y bola de 20 dp con el centro
    // de énfasis, que crece bajo el puntero.
    ui.c.fill_rrect(track, 2.0, c.off.with_alpha(0.55));
    ui.c.fill_rrect(Rect::new(track.x, track.y, track.w * f, track.h), 2.0, c.selected);
    let knob = Point::new(track.x + track.w * f, track.center().y);
    ui.c.fill_circle(knob, 10.0, c.segment);
    ui.c.stroke_circle(knob, 10.0, c.border, 1.0);
    let inner = if resp.pressed {
        5.0
    } else if resp.hovered {
        7.0
    } else {
        6.0
    };
    ui.c.fill_circle(knob, inner, c.selected);
    if held.is_some() {
        ui.request_anim();
    }
    drag_outcome(held, released, keyed, value)
}

/// Las opciones de una fila. En Rusty Files son una lista desplegable
/// (D145): el antiguo control segmentado de iOS se dibuja como `dropdown`,
/// con el ancho de la opción más larga para que no baile al cambiar.
pub fn segmented(ui: &mut Ui, ctl: &mut Ctl, id: WidgetId, slot: Rect, labels: &[&str], selected: usize) -> Option<usize> {
    dropdown(ui, ctl, id, slot, labels, selected)
}

/// La lista desplegable de Rusty Files: un botón con el valor elegido y la
/// doble flecha; al pulsarlo abre las opciones encima de todo. Devuelve la
/// opción elegida.
pub fn dropdown(ui: &mut Ui, ctl: &mut Ctl, id: WidgetId, slot: Rect, labels: &[&str], selected: usize) -> Option<usize> {
    let c = ctl.c();
    let st = TextStyle::new(14.0).color(c.text);
    let label = labels.get(selected).copied().unwrap_or("");
    let widest = labels.iter().map(|l| ui.c.measure(l, &st, slot.w).0).fold(0.0, f32::max);
    let w = (widest + 46.0).clamp(96.0, slot.w);
    let r = Rect::new(slot.right() - w, slot.center().y - BTN_H / 2.0, w, BTN_H);
    let resp = ui.interact(id, r, CursorKind::Hand);
    let (_, key) = ctl.focus(r, BTN_R);
    button_face(ui, r, resp.hovered || ctl.open == Some(id), resp.pressed, c);
    ui.c.text(label, Rect::new(r.x + 12.0, r.y, w - 40.0, r.h), &st);
    // La doble flecha (arriba y abajo).
    let (ax, ay) = (r.right() - 16.0, r.center().y);
    for dir in [-1.0f32, 1.0] {
        let tip = Point::new(ax, ay + dir * 6.5);
        let a = Point::new(ax - 3.5, ay + dir * 3.0);
        let b = Point::new(ax + 3.5, ay + dir * 3.0);
        ui.c.line(a, tip, c.text2, 1.4);
        ui.c.line(tip, b, c.text2, 1.4);
    }
    if resp.clicked || key == Some(CtlKey::Activate) {
        ctl.open_menu(ui, id, selected, !resp.clicked);
    }
    let n = labels.len();
    let mut out = match key {
        Some(CtlKey::Prev) if selected > 0 => Some(selected - 1),
        Some(CtlKey::Next) if selected + 1 < n => Some(selected + 1),
        _ => None,
    };
    if ctl.open == Some(id) {
        ctl.popup = Some(Popup {
            id,
            anchor: r,
            labels: labels.iter().map(|s| s.to_string()).collect(),
            selected,
        });
    }
    if let Some((pid, i)) = ctl.picked {
        if pid == id {
            ctl.picked = None;
            if i != selected {
                out = Some(i);
            }
        }
    }
    out
}

/// Un número (`label`, ya escrito con su unidad) y el contador − + de iOS,
/// de `min` a `max` en pasos de `step` (`range`). Mantener pulsado un botón
/// repite. Devuelve el valor nuevo, siempre dentro del rango.
pub fn stepper(ui: &mut Ui, ctl: &mut Ctl, id: WidgetId, slot: Rect, value: u32, range: (u32, u32, u32), label: &str) -> Option<u32> {
    let c = ctl.c();
    let r = Rect::new(slot.right() - 88.0, slot.center().y - BTN_H / 2.0, 88.0, BTN_H);
    let (_, key) = ctl.focus(r, BTN_R);
    button_face(ui, r, false, false, c);
    let half = r.w / 2.0;
    ui.c.line(
        Point::new(r.x + half, r.y + 6.0),
        Point::new(r.x + half, r.bottom() - 6.0),
        c.border,
        1.0,
    );
    let mut out = match key {
        Some(CtlKey::Prev) => Some(step_value(value, false, range)),
        Some(CtlKey::Next) | Some(CtlKey::Activate) => Some(step_value(value, true, range)),
        _ => None,
    };
    for (i, (icon, up)) in [(Icon::Minus, false), (Icon::Plus, true)].into_iter().enumerate() {
        let br = Rect::new(r.x + i as f32 * half, r.y, half, r.h);
        let bid = wid_n("set.step", id ^ i as u64);
        let resp = ui.interact(bid, br, CursorKind::Hand);
        let next = step_value(value, up, range);
        let can = next != value;
        let now = ui.now;
        let held_here = ctl.hold.filter(|(h, _)| *h == bid);
        let due = held_here.is_some_and(|(_, at)| now >= at);
        let just = resp.pressed && ui.input.just_pressed;
        if can && stepper_fires(just, resp.pressed, resp.clicked, held_here.is_some(), due) {
            out = Some(next);
            if resp.pressed {
                ctl.hold = Some((bid, now + if just { HOLD_DELAY } else { HOLD_EVERY }));
            }
        }
        if resp.pressed && can {
            ui.c.fill_rrect(br.inset(2.0, 2.0), BTN_R, c.hover);
            ui.request_anim();
        } else if resp.hovered && can {
            ui.c.fill_rrect(br.inset(2.0, 2.0), BTN_R, c.hover);
        }
        let color = if can { c.text } else { c.text2.with_alpha(0.35) };
        ui.c.icon(icon, Rect::from_center(br.center(), 14.0, 14.0), color);
    }
    if !ui.input.down {
        ctl.hold = None;
    }
    let st = TextStyle::new(14.0).color(c.text2).tabular().right();
    ui.c.text(label, Rect::new(slot.x, slot.y, r.x - slot.x - 12.0, slot.h), &st);
    out.filter(|v| *v != value)
}

/// Una opción con dibujo (las miniaturas de los estilos): se elige con un
/// clic, o con Espacio o Enter si tiene el foco; la elegida lleva el anillo
/// azul. Quien llama dibuja dentro de `r`. Devuelve si se eligió ahora.
pub fn choice_tile(ui: &mut Ui, ctl: &mut Ctl, id: WidgetId, r: Rect, selected: bool) -> bool {
    let c = ctl.c();
    let resp = ui.interact(id, r, CursorKind::Hand);
    let (_, key) = ctl.focus(r, 10.0);
    if selected {
        ui.c.stroke_rrect(r.inset(-3.5, -3.5), 11.0, c.selected, 2.0);
    } else if resp.hovered {
        ui.c.stroke_rrect(r.inset(-3.5, -3.5), 11.0, c.off.with_alpha(0.4), 1.0);
    }
    (resp.clicked || key == Some(CtlKey::Activate)) && !selected
}

/// Un botón de Fluent (fondo, borde y 4 dp de radio), como los de Rusty
/// Files ("Abrir", "Restablecer").
pub fn link_button(ui: &mut Ui, ctl: &mut Ctl, id: WidgetId, slot: Rect, label: &str) -> bool {
    let c = ctl.c();
    let st = TextStyle::new(14.0).color(c.text);
    let tw = ui.c.measure(label, &st, slot.w).0;
    let w = (tw + 24.0).max(80.0).min(slot.w);
    let r = Rect::new(slot.right() - w, slot.center().y - BTN_H / 2.0, w, BTN_H);
    let resp = ui.interact(id, r, CursorKind::Hand);
    let (_, key) = ctl.focus(r, BTN_R);
    button_face(ui, r, resp.hovered, resp.pressed, c);
    ui.c.text(label, r, &st.center());
    resp.clicked || key == Some(CtlKey::Activate)
}

/// La cara de un botón de Fluent: fondo, un poco más claro bajo el puntero,
/// y borde de 1 dp.
fn button_face(ui: &mut Ui, r: Rect, hovered: bool, pressed: bool, c: &SettingsColors) {
    ui.c.fill_rrect(r, BTN_R, c.hover);
    if hovered || pressed {
        ui.c.fill_rrect(r, BTN_R, c.hover);
    }
    ui.c.stroke_rrect(r.inset(0.5, 0.5), BTN_R - 0.5, c.border, 1.0);
}

/// Un valor de solo lectura a la derecha de la fila (la versión).
pub fn value_text(ui: &mut Ui, slot: Rect, text: &str, c: &SettingsColors) {
    ui.c.text(text, slot, &TextStyle::new(14.0).color(c.text2).right());
}

/// Si un botón del contador cuenta en este fotograma: al pulsarlo, al
/// repetir mientras se mantiene, o al soltar un toque tan rápido (touchpad)
/// que el fotograma de la pulsación no llegó a verlo.
fn stepper_fires(just_pressed: bool, pressed: bool, clicked: bool, fired_on_press: bool, repeat_due: bool) -> bool {
    if pressed {
        just_pressed || repeat_due
    } else {
        clicked && !fired_on_press
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_quick_tap_still_counts_once() {
        // Pulsación vista: cuenta al pulsar, no otra vez al soltar.
        assert!(stepper_fires(true, true, false, false, false));
        assert!(!stepper_fires(false, false, true, true, false));
        // Toque de touchpad: el botón subió antes del fotograma; queda el clic.
        assert!(stepper_fires(false, false, true, false, false));
        // Mantenido: solo cuando toca repetir.
        assert!(!stepper_fires(false, true, false, true, false));
        assert!(stepper_fires(false, true, false, true, true));
    }

    /// Las flechas señalan sin salirse, y Enter entrega la señalada a su
    /// control y cierra la lista.
    #[test]
    fn a_list_is_used_with_the_keyboard() {
        let mut ctl = Ctl {
            open: Some(7),
            cursor: 1,
            options: 3,
            ..Ctl::default()
        };
        ctl.menu_move(ListMove::Down);
        ctl.menu_move(ListMove::Down);
        assert_eq!(ctl.cursor, 2);
        ctl.menu_pick();
        assert_eq!(ctl.picked, Some((7, 2)));
        assert!(!ctl.menu_open());
        // Cerrada, Enter ya no es suyo.
        ctl.picked = None;
        ctl.menu_pick();
        assert_eq!(ctl.picked, None);
    }

    #[test]
    fn a_list_opens_below_its_button_or_above_if_it_does_not_fit() {
        let size = (800.0, 600.0);
        let high = menu_rect(Rect::new(600.0, 100.0, 120.0, 32.0), 4, size);
        assert_eq!(high.y, 136.0);
        assert_eq!(high.right(), 720.0, "alineada con el borde derecho del botón");
        let low = menu_rect(Rect::new(600.0, 540.0, 120.0, 32.0), 4, size);
        assert_eq!(low.bottom(), 536.0);
    }

    #[test]
    fn slider_reports_while_held() {
        let out = drag_outcome(Some(0.5), None, None, 1.0);
        assert_eq!(out.held, Some(0.5));
        assert_eq!(out.done, None);
    }

    #[test]
    fn preview_ends_when_the_drag_ends() {
        // Al soltar: el valor se entrega y la vista previa se acaba.
        let out = drag_outcome(Some(0.7), Some(0.7), None, 1.0);
        assert_eq!(out.held, None);
        assert_eq!(out.done, Some(0.7));
        // Soltado donde estaba: ni se entrega ni queda vista previa.
        let out = drag_outcome(None, Some(1.0), None, 1.0);
        assert_eq!((out.held, out.done), (None, None));
        // Con las flechas: se entrega sin vista previa.
        let out = drag_outcome(None, None, Some(1.05), 1.0);
        assert_eq!((out.held, out.done), (None, Some(1.05)));
    }
}
