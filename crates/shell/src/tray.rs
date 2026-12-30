//! Windows 11–style system tray partitioning, compact overflow flyout, and drag-and-drop.
use crate::app::App;
use crate::overlay::{Panel, Slot};
use crate::state::*;
use crate::ui::*;
use crate::views::topic;
use smooth_compose::painter::Shared;
use smooth_compose::Bitmap;
use smooth_core::config::{Edge, InputLanguage, Island};
use smooth_core::i18n::tr;
use smooth_core::layout::{partition_tray, TrayPartition};
use smooth_core::{rect, Rect};
use std::rc::Rc;

const COLS: usize = 5;
const TILE: f32 = 40.0;
const PAD: f32 = 8.0;
const DROP_H: f32 = 56.0;
const LANG_ROW: f32 = 34.0;
const LANG_GAP: f32 = 9.0;
const LANG_MIN_W: f32 = 168.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    Bar,
    Overflow,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// Insert into visible bar tray icons at this slot index (`0..=visible_bar_len`).
    Bar(usize),
    /// Move into the overflow flyout (unpin).
    Overflow,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Drag {
    pub key: String,
    pub origin: Origin,
    pub target: Option<Target>,
}

pub struct Grab {
    pub key: String,
    pub origin: Origin,
    pub monitor: isize,
    pub look: Rc<Bitmap>,
    pub size: (f32, f32),
    pub auto_opened: bool,
}

pub fn available(st: &State) -> Vec<usize> {
    st.tray.iter().enumerate().filter(|(_, i)| i.available()).map(|(i, _)| i).collect()
}

pub fn partition(st: &State, ctx: Ctx) -> TrayPartition {
    let tile = 32.0 * crate::views::bar::scale(st);
    let share = if st.cfg.bar.tray_show_all { 0.24 } else { 0.18 };
    let max_bar = ((ctx.w * share / tile) as usize).max(2);
    let avail: Vec<(&str, usize)> = st.tray.iter().enumerate().filter(|(_, i)| i.available()).map(|(idx, i)| (i.pin_key.as_str(), idx)).collect();
    partition_tray(&avail, &st.cfg.bar.tray_pins, st.cfg.bar.tray_show_all, max_bar)
}

pub fn label(st: &State, i: usize) -> String {
    let tip = &st.tray[i].tip;
    if tip.is_empty() {
        tr("App in the background").to_string()
    } else {
        tip.replace(['\r', '\n'], " ")
    }
}

pub fn icon(ui: &mut Ui, i: usize, q: Rect, draggable: bool) {
    let tip = label(ui.st, i);
    let drag = draggable.then(|| ui.st.tray[i].pin_key.clone());
    let s = ui.spot(q, &tip, (q.h * (11.0 / 32.0)).round(), Act::Tray(i));
    s.alt = Act::TrayMenu(i);
    s.tip = Some(tip);
    s.drag = drag;
    let icon = (q.h * 0.5).round().max(12.0);
    ui.picture(&IconRef::File(format!("tray:{i}")), q.center(icon, icon));
}

pub fn has_language_in_tray(st: &State) -> bool {
    st.cfg.bar.input_language == InputLanguage::Tray
}

pub fn has_overflow_content(st: &State, ctx: Ctx) -> bool {
    !partition(st, ctx).overflow.is_empty() || has_language_in_tray(st)
}

pub fn show_chevron(st: &State, ctx: Ctx) -> bool {
    partition(st, ctx).chevron || has_language_in_tray(st)
}

fn lang_min_width(st: &State, sh: &Shared) -> f32 {
    let text = if st.input.active.badge.is_empty() { tr("Input language") } else { st.input.active.badge.as_str() };
    let text_w = sh.measure(text, 12.5, 600, None).0.ceil();
    let mode_w = if st.input.mode.is_some() { 40.0 } else { 0.0 };
    (text_w + 68.0 + mode_w + PAD * 2.0).max(LANG_MIN_W)
}

pub fn flyout_size(st: &State, sh: &Shared, ctx: Ctx) -> (f32, f32) {
    let overflow = partition(st, ctx).overflow;
    let dragging = st.tray_drag.as_ref().is_some_and(|d| d.origin == Origin::Bar);
    let lang = has_language_in_tray(st);
    let lang_w = if lang { lang_min_width(st, sh) } else { 0.0 };
    if overflow.is_empty() {
        if dragging {
            let w = (sh.measure(tr("Drop here to hide"), 12.5, 600, None).0.ceil() + 36.0).max(148.0).max(lang_w);
            let h = if lang { DROP_H + LANG_GAP + LANG_ROW } else { DROP_H };
            return (w, h);
        }
        if lang {
            return (lang_w, LANG_ROW + PAD * 2.0);
        }
        return (TILE + PAD * 2.0, TILE + PAD * 2.0);
    }
    let cols = overflow.len().clamp(1, COLS);
    let rows = overflow.len().div_ceil(cols);
    let w = (cols as f32 * TILE + PAD * 2.0).max(lang_w);
    let footer = if lang { LANG_GAP + LANG_ROW } else { 0.0 };
    let max_h = (ctx.h - (crate::layout::strip(st) + 32.0)).max(TILE + PAD * 2.0 + footer);
    let h = (rows as f32 * TILE + PAD * 2.0 + footer).min(max_h);
    (w, h)
}

pub fn draw_flyout(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let area = ui.p.area();
    let targeted = st.tray_drag.as_ref().is_some_and(|d| d.target == Some(Target::Overflow));
    if targeted {
        ui.p.fill(area.inset(2.0, 2.0), 14.0, c.accent.alpha(0.14));
        ui.p.stroke(area.inset(1.0, 1.0), 15.0, 1.5, c.accent);
    }
    let overflow = partition(st, ui.ctx).overflow;
    let dragging = st.tray_drag.as_ref().is_some_and(|d| d.origin == Origin::Bar);
    let lang = has_language_in_tray(st);
    let mut a = area.inset(PAD, PAD);
    if lang {
        let footer = a.cut_bottom(LANG_ROW);
        draw_language_row(ui, footer);
        if !overflow.is_empty() || dragging {
            let sep = a.cut_bottom(LANG_GAP);
            ui.p.fill(rect(sep.x + 4.0, sep.cy() - 0.5, sep.w - 8.0, 1.0), 0.0, c.line);
        }
    }
    if overflow.is_empty() {
        if dragging {
            ui.center(tr("Drop here to hide"), a, 12.5, 600, if targeted { c.accent } else { c.dim });
        }
        return;
    }
    let cols = overflow.len().clamp(1, COLS);
    let total = overflow.len().div_ceil(cols) as f32 * TILE;
    if total > a.h + 0.5 {
        ui.out.body = Some((a, total));
    } else {
        draw_grid(ui, a, &overflow, cols);
    }
}

pub fn body_flyout(ui: &mut Ui) {
    let overflow = partition(ui.st, ui.ctx).overflow;
    if overflow.is_empty() {
        return;
    }
    let cols = overflow.len().clamp(1, COLS);
    draw_grid(ui, ui.p.area(), &overflow, cols);
}

pub fn draw_language_row(ui: &mut Ui, mut r: Rect) {
    let (st, c) = (ui.st, ui.c);
    let input = &st.input;
    let detail = &input.active.label;
    let options = || Act::Url("ms-settings:regionlanguage".into());
    if let Some(mode) = input.mode {
        let m = r.cut_left(34.0);
        ui.p.fill(m, 10.0, c.card);
        ui.center(mode, m, 13.0, 600, c.text);
        let spot = ui.spot(m, tr("Input mode"), 10.0, Act::ToggleInputMode);
        spot.detail = format!("{mode} · {detail}");
        spot.alt = options();
        spot.tip = Some(spot.detail.clone());
        r.cut_left(6.0);
    }
    ui.p.fill(r, 10.0, c.card);
    let mut inner = r.inset(10.0, 0.0);
    ui.p.icon(g::KEYBOARD, inner.cut_left(16.0), 14.0, c.dim);
    inner.cut_left(8.0);
    ui.p.icon(g::RIGHT, inner.cut_right(12.0), 10.0, c.dim);
    inner.cut_right(6.0);
    let text = if input.active.badge.is_empty() { tr("Input language") } else { input.active.badge.as_str() };
    ui.text(text, inner, 12.5, 600, c.text);
    let spot = ui.spot(r, tr("Input language"), 10.0, Act::Open(What::Menu(Menu::Keyboard)));
    spot.alt = options();
    spot.detail = detail.clone();
    spot.tip = Some(if detail.is_empty() { "Win + Space".into() } else { format!("{detail}  ·  Win + Space") });
}

fn draw_grid(ui: &mut Ui, a: Rect, overflow: &[usize], cols: usize) {
    let (st, c) = (ui.st, ui.c);
    let ox = a.x + ((a.w - cols as f32 * TILE) / 2.0).max(0.0).floor();
    for (n, &idx) in overflow.iter().enumerate() {
        let cell = rect(ox + (n % cols) as f32 * TILE, a.y + (n / cols) as f32 * TILE, TILE, TILE);
        let tile = cell.center(36.0, 36.0);
        let dragged = st.tray_drag.as_ref().is_some_and(|d| d.origin == Origin::Overflow && d.key == st.tray[idx].pin_key);
        if dragged {
            ui.p.fill(tile, 11.0, c.track);
        }
        icon(ui, idx, tile, true);
    }
}

impl App {
    pub fn start_tray_drag(&mut self, n: usize, origin: Origin, key: String, sx: i32, sy: i32) {
        let scale = self.screens[n].scale;
        let size = (38.0, 38.0);
        let (pw, ph) = ((size.0 * scale).ceil() as u32, (size.1 * scale).ceil() as u32);
        let bmp = self.st.tray.iter().position(|t| t.available() && t.pin_key == key).and_then(|i| self.st.icons.borrow().get(&format!("tray:{i}")).cloned().flatten());
        let pal = self.st.pal;
        let drawn = self.gfx.offscreen(pw, ph, scale, |p| {
            let a = p.area();
            p.fill(a, 11.0, if pal.dark { smooth_core::color::rgb(0x2c2c32) } else { smooth_core::color::rgb(0xf8f8fa) });
            p.stroke(a, 11.0, 1.0, pal.rim);
            let inner = a.center(18.0, 18.0);
            match &bmp {
                Some(b) => p.image(b, inner, 0.0, 1.0),
                None => p.icon(g::APPS, inner, 15.0, pal.text),
            }
        });
        let Ok(bgra) = drawn else { return };
        let look = Bitmap::new(pw, ph, bgra);
        let monitor = self.screens[n].m.id;
        self.grab = crate::input::Grab::Tray(Grab { key, origin, monitor, look, size, auto_opened: false });
        self.drag_tray(n, sx, sy);
    }

    pub fn drag_tray(&mut self, n: usize, sx: i32, sy: i32) {
        let crate::input::Grab::Tray(ref mut g) = self.grab else { return };
        let (key, origin, monitor, look, size) = (g.key.clone(), g.origin, g.monitor, g.look.clone(), g.size);
        for s in &mut self.screens {
            let _ = s.hold_at(self.motion, &look, size, (sx, sy), 0.0, (0.5, 0.5));
        }
        let (x, y) = self.screens[n].desktop_point(sx, sy);
        let show_all = self.st.cfg.bar.tray_show_all;
        let bar_rect = self.screens[n].surface(Slot::Bar(Island::Tray)).map(|s| s.rect);
        let pop_rect = self.screens[n].surface(Slot::Pop).filter(|s| s.what == What::Widget(Island::Tray)).map(|s| s.rect);

        let mut want_open = false;
        let target = if pop_rect.is_some_and(|r| r.inset(-8.0, -8.0).contains(x, y)) {
            (origin == Origin::Bar && !show_all).then_some(Target::Overflow)
        } else if let Some(b) = self.screens[n].surface(Slot::Bar(Island::Tray)) {
            let chevron = b.page.out.spots.iter().find(|s| matches!(&s.act, Act::Toggle(What::Widget(Island::Tray)))).map(|s| s.r.offset(b.rect.x, b.rect.y));
            if origin == Origin::Bar && !show_all && chevron.is_some_and(|r| r.inset(-4.0, -10.0).contains(x, y)) {
                want_open = pop_rect.is_none();
                Some(Target::Overflow)
            } else if b.rect.inset(-20.0, -16.0).contains(x, y) {
                let mut centres: Vec<f32> = b.page.out.spots.iter().filter(|s| s.drag.is_some()).map(|s| s.r.cx() + b.rect.x).collect();
                centres.sort_by(f32::total_cmp);
                let idx = centres.iter().filter(|&&cx| x > cx).count();
                Some(Target::Bar(idx))
            } else {
                if origin == Origin::Bar && !show_all && pop_rect.is_none() {
                    let away = match self.st.cfg.bar.edge {
                        Edge::Bottom => y < b.rect.y - 16.0,
                        Edge::Top => y > b.rect.bottom() + 16.0,
                    };
                    want_open = away;
                }
                None
            }
        } else {
            None
        };

        if want_open && self.shown.panel.is_none() {
            if let Some(from) = bar_rect {
                // Keep Win32 mouse capture intact: open without calling win::focus.
                self.shown.panel = Some(Panel { what: What::Widget(Island::Tray), monitor, from });
                self.st.tray_open = Some(monitor);
                if let crate::input::Grab::Tray(ref mut g) = self.grab {
                    g.auto_opened = true;
                }
                self.dirty |= topic::TRAY | topic::VIEW;
            }
        }

        let next = Some(Drag { key, origin, target });
        if self.st.tray_drag != next {
            self.st.tray_drag = next;
            self.dirty |= topic::TRAY | topic::VIEW;
        }
    }

    pub fn drop_tray(&mut self, n: Option<usize>, grab: Grab, commit: bool) {
        for s in &mut self.screens {
            s.let_go(self.motion, true);
        }
        let target = self.st.tray_drag.take().and_then(|d| d.target);
        self.dirty |= topic::TRAY | topic::VIEW;
        let idx = n.or_else(|| self.screens.iter().position(|s| s.m.id == grab.monitor));
        if commit {
            match target {
                Some(Target::Bar(slot)) => {
                    let ctx = idx.map(|i| self.screens[i].ctx).unwrap_or_default();
                    let bar_keys: Vec<String> = partition(&self.st, ctx).bar.into_iter().filter_map(|i| self.st.tray.get(i).map(|t| t.pin_key.clone())).collect();
                    let refs: Vec<&str> = bar_keys.iter().map(String::as_str).collect();
                    let seed = self.st.cfg.bar.tray_show_all;
                    self.set(|c| c.bar.pin_tray_at(&grab.key, slot, &refs, seed));
                    if let Some(i) = idx {
                        self.screens[i].land(Island::Tray, self.motion);
                    }
                    let empty_overflow = !has_overflow_content(&self.st, ctx);
                    if self.panel() == Some(&What::Widget(Island::Tray)) && (grab.auto_opened || empty_overflow) {
                        self.close(false);
                    }
                    return;
                }
                Some(Target::Overflow) if !self.st.cfg.bar.tray_show_all => {
                    self.set(|c| c.bar.unpin_tray(&grab.key));
                    if grab.auto_opened && self.panel() == Some(&What::Widget(Island::Tray)) {
                        self.close(false);
                    }
                    return;
                }
                _ => {}
            }
        }
        if grab.auto_opened && self.panel() == Some(&What::Widget(Island::Tray)) {
            self.close(false);
        }
    }
}
