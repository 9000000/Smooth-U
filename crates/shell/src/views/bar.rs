//! The bar: the islands and the pill at rest.
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_compose::Align;
use smooth_core::agents::Phase;
use smooth_core::color::{Color, Palette};
use smooth_core::config::{Ai, Count, Detail, DiskShows, Edge, InputLanguage, Island, StartIcon};
use smooth_core::date::{countdown, minutes, Date};
use smooth_core::feeds::Sky;
use smooth_core::i18n::{chinese, plural, span, tr};
use smooth_core::{rect, Rect};

pub const H: f32 = 40.0;
pub const SLOT: f32 = 42.0;
/// The sprite of the mark, among those of the apps.
pub const START: &str = "start:";
/// The picture of a screenshot in the pill.
const SHOT_H: f32 = 34.0;
const SHOT_GAP: f32 = 6.0;
pub const SHOT_ROUND: f32 = 10.0;
pub const CODE_SIZE: (f32, f32) = (400.0, 196.0);

pub fn height(st: &State) -> f32 {
    st.cfg.bar.height
}
pub fn scale(st: &State) -> f32 {
    st.cfg.bar.scale()
}
pub fn font_scale(st: &State) -> f32 {
    scale(st) * st.cfg.bar.font_scale()
}
pub fn slot(st: &State) -> f32 {
    let s = scale(st);
    (SLOT * s).max(st.cfg.bar.icon_size + 10.0 * s).round()
}
/// Minimum and target widths for expanded open app buttons (~2× icon width + padding).
pub fn wide_bounds(st: &State) -> (f32, f32) {
    let s = scale(st);
    let slot = slot(st);
    let icon = st.cfg.bar.icon_size;
    let max = (icon * 2.0 + 18.0 * s).max((slot * 1.65).round()).min((slot * 2.0).round()).round();
    let min = (icon + 26.0 * s).max((slot * 1.28).round()).min(max).round();
    (min, max)
}
pub fn shot_round(st: &State) -> f32 {
    SHOT_ROUND * scale(st)
}

#[derive(Clone, Debug)]
pub struct AppEntry {
    pub task: smooth_core::tasks::Task,
    /// Present in `Split` mode when this button represents one specific window.
    pub window: Option<isize>,
}
impl AppEntry {
    pub fn open(&self) -> bool {
        self.window.is_some() || !self.task.windows.is_empty()
    }
    pub fn sprite_key(&self) -> String {
        match self.window {
            Some(h) => format!("win:{h}"),
            None => self.task.id.clone(),
        }
    }
}

/// Entries shown inside `Island::Apps` for one screen, honoring `AppButtons` and grouped fallback.
pub fn app_entries(st: &State, monitor: isize, grouped: bool) -> Vec<AppEntry> {
    let split = !grouped && st.cfg.bar.app_buttons == smooth_core::config::AppButtons::Split;
    let mut out = Vec::new();
    for task in st.tasks_on(monitor) {
        if split && !task.windows.is_empty() {
            for h in st.ordered_windows(&task) {
                out.push(AppEntry { task: task.clone(), window: Some(h) });
            }
        } else {
            out.push(AppEntry { task, window: None });
        }
    }
    out
}

/// Two stacked text lines fitted safely inside `r`, even when bar font scale is enlarged.
fn two_lines(r: Rect, fs: f32) -> (Rect, Rect) {
    let h1 = (18.0 * fs).min(r.h * 0.54);
    let h2 = (16.0 * fs).min(r.h * 0.44);
    let top = (r.cy() - (h1 + h2) * 0.5).max(r.y + 1.0);
    (rect(r.x, top, r.w, h1), rect(r.x, top + h1, r.w, h2))
}

/// Lays things out from left to right. Without a painter it only measures.
pub(super) struct Flow<'u, 'a, 'p> {
    pub(super) ui: Option<&'u mut Ui<'a, 'p>>,
    pub(super) sh: &'u Shared,
    pub(super) c: Palette,
    pub(super) x: f32,
    pub(super) h: f32,
    pub(super) s: f32,
    pub(super) fs: f32,
}
impl<'a, 'p> Flow<'_, 'a, 'p> {
    pub(super) fn add(&mut self, w: f32, f: impl FnOnce(&mut Ui<'a, 'p>, Rect)) {
        self.add_raw(w * self.s, f);
    }
    pub(super) fn add_raw(&mut self, w: f32, f: impl FnOnce(&mut Ui<'a, 'p>, Rect)) {
        let r = rect(self.x, 0.0, w, self.h);
        if let Some(ui) = &mut self.ui {
            f(ui, r);
        }
        self.x += w;
    }
    pub(super) fn gap(&mut self, w: f32) {
        self.x += w * self.s;
    }
    pub(super) fn text(&mut self, s: &str, size: f32, weight: u16, col: Color) {
        self.sized(s, s, size, weight, col);
    }
    /// Text in the space `like` would take, so that the island does not twitch with every digit.
    pub(super) fn sized(&mut self, s: &str, like: &str, size: f32, weight: u16, col: Color) {
        let size = size * self.fs;
        let w = self.sh.measure(s, size, weight, None).0.max(self.sh.measure(like, size, weight, None).0).ceil() + 1.0;
        self.add_raw(w, |ui, r| ui.text(s, r, size, weight, col));
    }
    pub(super) fn icon(&mut self, glyph: char, size: f32, col: Color) {
        let size = size * self.s;
        self.add_raw(size + 2.0 * self.s, |ui, r| ui.p.icon(glyph, r, size, col));
    }
}

pub fn size(st: &State, sh: &Shared, ctx: Ctx, i: Island) -> (f32, f32) {
    let h = if i == Island::Pill { pill_height(st) } else { height(st) };
    let mut f = Flow { ui: None, sh, c: st.pal, x: 0.0, h, s: scale(st), fs: font_scale(st) };
    island(&mut f, st, ctx, i, false);
    (f.x.ceil(), h)
}
pub fn pill_height(st: &State) -> f32 {
    match st.pill() {
        Pill::Toast => (62.0 * scale(st)).max(44.0 * font_scale(st)).round(),
        _ => height(st),
    }
}
pub fn draw(ui: &mut Ui, i: Island) {
    let (st, ctx, c, h) = (ui.st, ui.ctx, ui.c, ui.p.area().h);
    let sh = ui.p.shared();
    if let Some(whole) = whole(st, i) {
        let a = ui.p.area();
        let s = ui.spot(a, &whole.0, a.h / 2.0, whole.1);
        s.alt = Act::Open(What::Menu(Menu::Bar));
        s.detail = detail(st, i);
        s.take = st.shot.map(|s| s.id).filter(|_| i == Island::Pill && st.pill() == Pill::Shot);
        // Without words on it, it says them when pointed at.
        s.tip = match i {
            Island::Ai if st.cfg.ai.detail == Detail::Rings => Some(s.detail.clone()),
            Island::Charge => Some(s.detail.clone()),
            Island::ShowDesktop => Some(s.label.clone()),
            _ => None,
        };
    }
    island(&mut Flow { ui: Some(ui), sh, c, x: 0.0, h, s: scale(st), fs: font_scale(st) }, st, ctx, i, false);
}

/// What an island says, in words.
fn detail(st: &State, i: Island) -> String {
    let s = &st.stats;
    match i {
        Island::Charge => super::charge::summary(&st.charges),
        Island::Memory if s.mem_total > 0 => format!("{}, {}", percent(s.mem_used as f32 / s.mem_total as f32), bytes(s.mem_used)),
        Island::Cpu => percent(s.cpu),
        Island::Disk => s.disks.first().map_or(String::new(), |d| match st.cfg.bar.disk {
            DiskShows::Free => format!("{}: {}", d.letter, tr("{} free").replace("{}", &bytes(d.free))),
            DiskShows::Activity => format!("{}: {}", d.letter, tr("{} active").replace("{}", &percent(d.busy))),
        }),
        Island::Network => format!("{} {}, {} {}", tr("Download"), speed(s.down), tr("Upload"), speed(s.up)),
        Island::Ai => {
            let all: Vec<_> = on_bar(st).map(|(p, w)| format!("{} {}", p.name, percent(st.cfg.ai.shown(w.used / 100.0)))).collect();
            let what = if st.cfg.ai.count == Count::Left && !all.is_empty() { format!("{} ", tr("Left:")) } else { String::new() };
            what + &all.join(", ")
        }
        Island::ScreenTime => span(st.screen.total(Date::of(st.now))),
        _ => String::new(),
    }
}

/// Islands that are one big button: what they are called and what they open.
fn whole(st: &State, i: Island) -> Option<(String, Act)> {
    let w = |s: &'static str| Some((tr(s).to_string(), Act::Toggle(What::Widget(i))));
    match i {
        Island::Pill => Some(match st.pill() {
            Pill::Toast => {
                let t = st.toast.as_ref()?;
                (
                    format!("{}: {}. {}", t.note.app, t.note.title, t.note.body),
                    match &t.to {
                        To::Sender => Act::NoteOpen(t.note.id),
                        To::Thread(id) => Act::Agent(id.clone()),
                        To::Update => Act::Open(What::Update),
                    },
                )
            }
            Pill::Agents => match st.busy_agents()[..] {
                [a] => (format!("{}: {}", a.title, doing(a.phase)), Act::Agent(a.id.clone())),
                _ => ("T3 Code".into(), st.t3().map_or(Act::Toggle(What::Home), |a| Act::App(a.id.clone()))),
            },
            Pill::Shot => (tr("Screenshot").into(), Act::Open(What::Shot)),
            Pill::Code => (format!("{}: {}", tr("Copy"), st.code.as_ref()?.digits), Act::CopyCode),
            Pill::Media => (st.track.as_ref().map(|t| format!("{} – {}", t.title, t.artist))?, Act::Toggle(What::Home)),
            _ => (tr("Home").to_string(), Act::Toggle(What::Home)),
        }),
        Island::Memory => w("Memory"),
        Island::Cpu => w("Processor"),
        Island::Charge => w("Device charge"),
        Island::Disk => w("Disks"),
        Island::Network => w("Network"),
        Island::Ai => w("AI limits"),
        Island::Github => w("GitHub"),
        Island::ScreenTime => w("Screen time"),
        Island::Wallpaper => w("Wallpaper"),
        Island::ShowDesktop => Some((super::settings::island_name(i).into(), Act::ShowDesktop)),
        Island::Status | Island::Apps | Island::Tray => None,
    }
}

/// The AI accounts on the bar, each with the limit that stands for it.
fn on_bar(st: &State) -> impl Iterator<Item = (&smooth_core::usage::Plan, smooth_core::usage::Window)> {
    let seats = smooth_core::usage::seats(&st.cfg.ai, &st.accounts);
    st.accounts.iter().zip(seats).filter(|x| x.1 == smooth_core::config::Seat::Bar).filter_map(|(p, _)| Some((p, p.main(st.cfg.ai.number, utc(st))?)))
}

pub fn percent(v: f32) -> String {
    smooth_core::i18n::percent((v.clamp(0.0, 1.0) * 100.0).round() as u32)
}
pub fn load_color(c: &Palette, v: f32) -> Color {
    if v > 0.92 {
        c.bad
    } else if v > 0.8 {
        c.warn
    } else {
        c.accent
    }
}
/// The empty part next to it. That is all there is to see of a limit with nothing left, so it has to say so.
pub fn load_track(c: &Palette, v: f32) -> Color {
    if v > 0.8 {
        load_color(c, v).alpha(0.3)
    } else {
        c.track
    }
}
/// How far a limit is used, in words.
pub fn limit(ai: &Ai, used: f32) -> String {
    let p = percent(ai.shown(used / 100.0));
    match ai.count {
        Count::Left => tr("{} left").replace("{}", &p),
        Count::Used => p,
    }
}
pub fn speed(v: f64) -> String {
    format!("{}{}", bytes(v as u64), tr("/s"))
}

pub(super) const GAUGE: f32 = 24.0;
pub(super) const GAUGE_GAP: f32 = 7.0;
fn gauge(f: &mut Flow, v: f32, glyph: char) {
    let fill = load_color(&f.c, v);
    ringed(f, v, fill, glyph);
}
pub(super) fn ringed(f: &mut Flow, v: f32, fill: Color, glyph: char) {
    let (c, s) = (f.c, f.s);
    f.add(GAUGE, |ui, r| {
        ui.p.ring(r.cx(), r.cy(), 11.0 * s, 2.4 * s, v, fill, c.track);
        ui.p.icon(glyph, r, 10.0 * s, c.dim);
    });
}

pub(super) fn sky_glyph(s: Sky, day: bool) -> &'static str {
    match s {
        Sky::Clear if day => "☀️",
        Sky::Clear => "🌙",
        Sky::Partly if day => "⛅",
        Sky::Partly | Sky::Cloudy | Sky::Fog => "☁️",
        Sky::Rain => "🌧️",
        Sky::Snow => "🌨️",
        Sky::Storm => "⛈️",
    }
}
pub fn degrees(st: &State, t: f32) -> String {
    let t = if st.cfg.weather.units == smooth_core::config::Units::Fahrenheit { t * 1.8 + 32.0 } else { t };
    format!("{}°", t.round() as i32)
}
pub fn net_glyph(st: &State) -> char {
    let n = &st.net;
    if n.name.is_empty() {
        g::OFFLINE
    } else if n.wireless {
        g::WIFI[n.bars.min(4) as usize]
    } else {
        g::ETHERNET
    }
}
pub fn volume_glyph(st: &State) -> char {
    level_glyph(st.sound.volume, st.sound.muted)
}
pub fn level_glyph(level: f32, muted: bool) -> char {
    match (level * 100.0) as u32 {
        _ if muted => g::MUTE,
        0 => g::VOLUME[0],
        1..=33 => g::VOLUME[1],
        34..=66 => g::VOLUME[2],
        _ => g::VOLUME[3],
    }
}
pub fn battery_glyph(b: &smooth_platform::power::Battery) -> char {
    let i = (b.percent as usize + 5) / 10;
    if b.plugged {
        g::CHARGING[i.min(10)]
    } else {
        g::BATTERY[i.min(10)]
    }
}

pub fn compact_size(st: &State, sh: &Shared, ctx: Ctx) -> (f32, f32) {
    let mut f = Flow { ui: None, sh, c: st.pal, x: 0.0, h: 34.0, s: 1.0, fs: 1.0 };
    island(&mut f, st, ctx, Island::Status, true);
    (f.x.ceil(), f.h)
}
pub fn compact(ui: &mut Ui) {
    let (st, ctx, c, h) = (ui.st, ui.ctx, ui.c, ui.p.area().h);
    let sh = ui.p.shared();
    island(&mut Flow { ui: Some(ui), sh, c, x: 0.0, h, s: 1.0, fs: 1.0 }, st, ctx, Island::Status, true);
}
fn tray(f: &mut Flow, st: &State, ctx: Ctx) {
    let part = crate::tray::partition(st, ctx);
    let chevron = crate::tray::show_chevron(st, ctx);
    if part.bar.is_empty() && !chevron {
        return;
    }
    let (c, s) = (f.c, f.s);
    let tile = 32.0 * s;
    let open = st.tray_open == Some(ctx.monitor);
    let drag = st.tray_drag.as_ref();
    let drop_slot = drag.and_then(|d| match d.target {
        Some(crate::tray::Target::Bar(idx)) => Some(idx),
        _ => None,
    });
    let unpin_hover = drag.is_some_and(|d| d.origin == crate::tray::Origin::Bar && d.target == Some(crate::tray::Target::Overflow));
    f.gap(5.0);
    if chevron {
        let glyph = match (st.cfg.bar.edge, open) {
            (Edge::Bottom, false) | (Edge::Top, true) => g::UP,
            (Edge::Bottom, true) | (Edge::Top, false) => g::DOWN,
        };
        f.add(26.0, |ui, r| {
            let q = r.center(24.0 * s, tile);
            if unpin_hover {
                ui.p.fill(q, 10.0 * s, c.accent.alpha(0.24));
                ui.p.stroke(q, 10.0 * s, 1.0, c.accent);
            } else if open {
                ui.p.fill(q, 10.0 * s, c.track);
            }
            ui.p.icon(
                glyph,
                q,
                11.0 * s,
                if unpin_hover {
                    c.accent
                } else if open {
                    c.text
                } else {
                    c.dim
                },
            );
            let spot = ui.spot(q, tr("Show hidden icons"), 10.0 * s, Act::Toggle(What::Widget(Island::Tray)));
            spot.alt = Act::Open(What::Menu(Menu::Bar));
            spot.tip = Some(tr("Show hidden icons").into());
            spot.role = Role::Toggle(open);
            if part.bar.is_empty() && drop_slot.is_some() {
                ui.p.fill(rect(r.right() - 1.0 * s, r.cy() - 10.0 * s, 3.0 * s, 20.0 * s), 1.5 * s, c.accent);
            }
        });
        if !part.bar.is_empty() {
            f.gap(2.0);
        }
    }
    for (pos, &i) in part.bar.iter().enumerate() {
        let is_last = pos + 1 == part.bar.len();
        f.add(32.0, |ui, r| {
            let q = r.center(tile, tile);
            let dragged = drag.is_some_and(|d| d.origin == crate::tray::Origin::Bar && d.key == st.tray[i].pin_key);
            if dragged {
                ui.p.fill(q, 10.0 * s, c.track);
            }
            crate::tray::icon(ui, i, q, true);
            if drop_slot == Some(pos) {
                ui.p.fill(rect(r.x - 1.5 * s, r.cy() - 10.0 * s, 3.0 * s, 20.0 * s), 1.5 * s, c.accent);
            } else if is_last && drop_slot == Some(part.bar.len()) {
                ui.p.fill(rect(r.right() - 1.5 * s, r.cy() - 10.0 * s, 3.0 * s, 20.0 * s), 1.5 * s, c.accent);
            }
        });
    }
    f.gap(5.0);
}

fn island(f: &mut Flow, st: &State, ctx: Ctx, i: Island, mini: bool) {
    let (c, s, fs) = (f.c, f.s, f.fs);
    let day = Date::of(st.now);
    match i {
        Island::Pill => return pill(f, st),
        Island::Apps => return apps(f, st, ctx),
        Island::Tray => return tray(f, st, ctx),
        Island::Charge => return super::charge::charge_rings(f, st),
        Island::ShowDesktop => return f.add(H, |ui, r| ui.p.icon(g::SCREEN, r, 18.0 * s, c.text)),
        Island::Status => {
            f.gap(6.0);
            let chunk = |f: &mut Flow, label: &str, detail: String, act: Act, draw: &mut dyn FnMut(&mut Flow)| {
                let from = f.x;
                // The clickable area goes under what is drawn, so reserve it first.
                f.gap(9.0);
                draw(f);
                f.gap(9.0);
                let r = rect(from, 4.0 * f.s, f.x - from, f.h - 8.0 * f.s);
                if let Some(ui) = &mut f.ui {
                    let s = ui.spot(r, label, 16.0 * f.s, act);
                    s.alt = Act::Open(What::Menu(Menu::Bar));
                    s.detail = detail;
                }
            };
            let small = &st.cfg.compact;
            if let Some(w) = st.weather.as_ref().filter(|_| !mini) {
                chunk(f, tr("Weather"), degrees(st, w.temp), Act::Toggle(What::Weather), &mut |f| {
                    f.text(sky_glyph(w.sky, w.day), 14.0, 400, c.text);
                    f.gap(5.0);
                    f.text(&degrees(st, w.temp), 13.0, 600, c.text);
                });
            }
            let status = !mini || small.status;
            let battery = st.battery.as_ref().filter(|_| !mini || small.battery);
            if status || battery.is_some() {
                let now = format!("{}, {}", if st.net.name.is_empty() { tr("Not connected") } else { &st.net.name }, percent(st.sound.volume));
                chunk(f, tr("Quick settings"), now, Act::Toggle(What::Quick(Quick::Main)), &mut |f| {
                    if status {
                        if !st.in_use.microphone.is_empty() {
                            f.icon(g::MIC, 13.0, c.warn);
                            f.gap(7.0);
                        }
                        if !st.in_use.camera.is_empty() {
                            f.icon(g::CAMERA, 13.0, c.good);
                            f.gap(7.0);
                        }
                        f.icon(net_glyph(st), 15.0, if st.net.online { c.text } else { c.dim });
                        f.gap(8.0);
                        f.icon(volume_glyph(st), 15.0, if st.sound.muted { c.dim } else { c.text });
                    }
                    if let Some(b) = battery {
                        if status {
                            f.gap(8.0);
                        }
                        f.icon(battery_glyph(b), 17.0, if b.percent <= 10 && !b.plugged { c.bad } else { c.text });
                        f.gap(3.0);
                        f.sized(&format!("{}%", b.percent), "88%", 12.5, 400, c.dim);
                    }
                });
            }
            if if mini { small.language } else { st.cfg.bar.input_language == InputLanguage::Bar } {
                let input = &st.input;
                let detail = &input.active.label;
                let options = || Act::Url("ms-settings:regionlanguage".into());
                let font_boost = (fs / s.max(0.01)).max(1.0);
                let mut width = 56.0 * font_boost;
                if let Some(mode) = input.mode {
                    let mw = 28.0 * font_boost;
                    width -= mw;
                    f.add(mw, |ui, r| {
                        ui.center(mode, r, (14.0 * fs).min(r.h * 0.65), 400, c.text);
                        let spot = ui.spot(r.inset(0.0, 4.0 * s), tr("Input mode"), 12.0 * s, Act::ToggleInputMode);
                        spot.detail = format!("{mode} · {detail}");
                        spot.alt = options();
                        spot.tip = Some(spot.detail.clone());
                    });
                }
                f.add(width, |ui, r| {
                    let badge = &input.active.badge;
                    if badge.is_empty() {
                        ui.p.icon(g::KEYBOARD, r, 16.0 * s, c.text);
                    } else {
                        let base = if badge.len() == 3 && badge.is_ascii() { 12.0 } else { 14.0 };
                        ui.center(badge, r, (base * fs).min(r.h * 0.65), 400, c.text);
                    }
                    let spot = ui.spot(r.inset(0.0, 4.0 * s), tr("Input language"), 12.0 * s, Act::Open(What::Menu(Menu::Keyboard)));
                    spot.alt = options();
                    spot.detail = detail.clone();
                    spot.tip = Some(format!("{detail}  ·  Win + Space"));
                });
            }
            if !mini || small.date || small.time || f.x <= 6.0 * s {
                let time = !mini || small.time || !small.date;
                let now = smooth_core::i18n::long_date(day) + ", " + &st.clock_now();
                chunk(f, tr("Clock"), now, Act::Toggle(What::Clock), &mut |f| {
                    if !mini || small.date {
                        f.text(&st.date(day, st.cfg.general.date), 13.0, 400, c.dim);
                        if time {
                            f.gap(7.0);
                        }
                    }
                    if time {
                        f.sized(&st.clock_now(), &st.clock_sample(), 13.5, 600, c.text);
                    }
                });
            }
            f.gap(6.0);
            return;
        }
        _ => {}
    }
    f.gap(10.0);
    match i {
        Island::Memory => {
            let s = &st.stats;
            let v = if s.mem_total > 0 { s.mem_used as f32 / s.mem_total as f32 } else { 0.0 };
            gauge(f, v, g::MEMORY);
            f.gap(8.0);
            f.sized(&percent(v), "88%", 13.0, 600, c.text);
            f.gap(6.0);
            f.sized(&bytes(s.mem_used), &bytes(s.mem_total), 12.5, 400, c.dim);
        }
        Island::Cpu => {
            let v = st.stats.cpu;
            f.icon(g::CPU, 15.0, c.dim);
            f.gap(7.0);
            f.sized(&percent(v), "88%", 13.0, 600, c.text);
            f.gap(8.0);
            f.add(52.0, |ui, r| {
                let mut h: Vec<f32> = st.cpu.iter().copied().collect();
                while h.len() < 30 {
                    h.insert(0, 0.0);
                }
                ui.p.chart(rect(r.x, 11.0 * s, r.w, r.h - 22.0 * s), &h[h.len() - 30..], 1.6 * s, load_color(&c, v), true);
            });
        }
        Island::Disk => {
            let d = st.stats.disks.first().cloned().unwrap_or_default();
            match st.cfg.bar.disk {
                DiskShows::Free => {
                    let v = if d.total > 0 { 1.0 - d.free as f32 / d.total as f32 } else { 0.0 };
                    gauge(f, v, g::DISK);
                    f.gap(8.0);
                    f.text(&bytes(d.free), 13.0, 600, c.text);
                    f.gap(5.0);
                    f.text(tr("free"), 12.5, 400, c.dim);
                }
                DiskShows::Activity => {
                    gauge(f, d.busy, g::DISK);
                    f.gap(8.0);
                    f.sized(&percent(d.busy), "88%", 13.0, 600, c.text);
                }
            }
        }
        Island::Network => {
            for (glyph, v) in [('↓', st.stats.down), ('↑', st.stats.up)] {
                f.text(&glyph.to_string(), 13.0, 600, c.accent);
                f.gap(4.0);
                f.sized(&speed(v), "88.8 MB/s", 12.5, 400, c.text);
                f.gap(if glyph == '↓' { 8.0 } else { 0.0 });
            }
        }
        Island::Ai => {
            let mut any = false;
            let cfg = &st.cfg.ai;
            if cfg.detail == Detail::Rings && on_bar(st).next().is_some() {
                // One small thing, quiet until a limit is nearly used up. The rest is a click away.
                let edge = (f.h - 24.0 * s) / 2.0;
                f.x = edge;
                f.add(24.0, |ui, r| {
                    for (i, (_, w)) in on_bar(st).take(3).enumerate() {
                        let v = w.used / 100.0;
                        ui.p.ring(r.cx(), r.cy(), (10.6 - 3.7 * i as f32) * s, 2.3 * s, cfg.shown(v), if v > 0.8 { load_color(&c, v) } else { c.dim }, load_track(&c, v));
                    }
                });
                f.x += edge;
                return;
            }
            for (p, w) in on_bar(st) {
                let v = w.used / 100.0;
                let shown = cfg.shown(v);
                f.gap(if any { 12.0 } else { 0.0 });
                any = true;
                f.add(20.0, |ui, r| ui.p.ring(r.cx(), r.cy(), 8.5 * s, 3.0 * s, shown, load_color(&c, v), load_track(&c, v)));
                f.gap(7.0);
                if cfg.detail == Detail::Names {
                    f.text(&p.name, 12.5, 400, c.dim);
                    f.gap(5.0);
                }
                f.sized(&percent(shown), "88%", 13.0, 600, c.text);
            }
            if !any {
                f.icon(g::BOLT, 14.0, c.dim);
                f.gap(7.0);
                f.text(tr("AI limits"), 12.5, 400, c.dim);
            }
        }
        Island::Github => {
            let today = st.github.iter().find(|d| d.0 == day).map_or(0, |d| d.2);
            f.icon(g::CODE, 14.0, c.dim);
            f.gap(8.0);
            if chinese() {
                f.text(tr("today"), 12.5, 400, c.dim);
                f.gap(5.0);
                f.text(&today.to_string(), 13.0, 600, c.text);
            } else {
                f.text(&today.to_string(), 13.0, 600, c.text);
                f.gap(5.0);
                f.text(tr("today"), 12.5, 400, c.dim);
            }
            f.gap(9.0);
            for i in (0..7).rev() {
                let level = st.github.iter().find(|d| d.0 == day.add(-i)).map_or(0, |d| d.1);
                f.add(10.0, |ui, r| ui.p.fill(r.center(10.0 * s, 10.0 * s), 3.0 * s, level_color(&c, level)));
                f.gap(if i > 0 { 3.0 } else { 0.0 });
            }
        }
        Island::ScreenTime => {
            for (id, _) in st.screen.top(day, 3) {
                f.add(20.0, |ui, r| ui.picture(&IconRef::App(id), r.center(20.0 * s, 20.0 * s)));
                f.gap(3.0);
            }
            f.gap(5.0);
            f.text(&span(st.screen.total(day)), 13.0, 600, c.text);
        }
        Island::Wallpaper => {
            f.x = 5.0 * s;
            f.add(74.0, |ui, r| {
                let r = r.inset(0.0, 5.0 * s);
                match &st.wallpaper {
                    Some(b) => ui.p.image(b, r, r.h / 2.0, 1.0),
                    None => ui.p.fill(r, r.h / 2.0, c.track),
                }
            });
            f.gap(5.0);
            return;
        }
        _ => {}
    }
    f.gap(14.0);
}

/// Seconds since 1970 in UTC; the state keeps local time.
pub fn utc(_: &State) -> i64 {
    smooth_platform::util::now()
}
pub fn level_color(c: &Palette, level: u8) -> Color {
    match level {
        0 => c.track,
        n => c.accent.alpha([0.35, 0.55, 0.78, 1.0][(n as usize - 1).min(3)]),
    }
}

fn apps(f: &mut Flow, st: &State, ctx: Ctx) {
    let (c, s, fs) = (f.c, f.s, f.fs);
    let icon = st.cfg.bar.icon_size;
    let slot = slot(st);
    let wide = ctx.app_wide.max(slot);
    let start_box = ((slot - 6.0 * s).max(icon), (f.h - 8.0 * s).max(icon));
    let app_box = ((slot - 4.0 * s).max(icon), (f.h - 6.0 * s).max(icon));
    f.gap(5.0);
    f.add_raw(slot, |ui, r| {
        let a = r.center(start_box.0, start_box.1);
        let draw = match st.cfg.bar.start_icon {
            StartIcon::Custom if !st.cfg.bar.start_icon_path.is_empty() => match ui.st.icon(&st.cfg.bar.start_icon_path) {
                Some(b) => Drawn::Icon(b, 1.0),
                None => Drawn::Mark(StartIcon::Smooth),
            },
            style => Drawn::Mark(style),
        };
        ui.out.sprites.push(Sprite { key: START.into(), r: a.center(icon, icon), draw, magnify: true });
        let spot = ui.spot(a, tr("Start"), 11.0 * s, Act::Toggle(What::Start));
        spot.alt = Act::Open(What::Menu(Menu::Power));
        spot.pic = Some(START.into());
    });
    let entries = app_entries(st, ctx.monitor, ctx.app_grouped);
    let n = entries.len().min(ctx.apps);
    for entry in &entries[..n] {
        let open = entry.open();
        let expanded = open && wide > slot + 0.5;
        let width = if expanded { wide } else { slot };
        f.add_raw(width, |ui, r| {
            let t = &entry.task;
            let name = st.app_name(&t.id);
            let (on, alert, title, act, alt) = match entry.window {
                Some(h) => {
                    let w_title = st.wins.iter().find(|w| w.hwnd == h).map(|w| w.title.as_str()).filter(|s| !s.is_empty()).unwrap_or(&name);
                    (st.active == h, st.attention.contains(&h), w_title.to_string(), Act::BarWindow(h), Act::Open(What::Menu(Menu::AppWindow(t.id.clone(), h))))
                }
                None => {
                    let count_str = if t.windows.is_empty() { String::new() } else { format!(", {}", plural(t.windows.len() as u64, "window", "windows")) };
                    (t.windows.contains(&st.active), st.alert(t), format!("{name}{count_str}"), Act::App(t.id.clone()), Act::Open(What::Menu(Menu::App(t.id.clone()))))
                }
            };
            let sprite_key = entry.sprite_key();
            let (spot_r, radius) = if expanded {
                let btn = r.center((width - 4.0 * s).max(icon + 6.0 * s), app_box.1);
                let rad = (10.0 * s).min(btn.h / 2.0);
                let (fill, rim) = if alert {
                    (c.warn.alpha(0.20), c.warn.alpha(0.45))
                } else if on {
                    (if c.dark { c.raised } else { c.raised.alpha(0.72) }, if c.dark { c.rim } else { c.line })
                } else {
                    (c.card, c.line.alpha(c.line.a * 0.85))
                };
                ui.p.fill(btn, rad, fill);
                ui.p.stroke(btn, rad, 1.0, rim);
                (btn, rad)
            } else {
                (r.center(app_box.0, app_box.1), 11.0 * s)
            };
            let spot = ui.spot(spot_r, &title, radius, act);
            spot.alt = alt;
            spot.tip = Some(match entry.window {
                Some(_) => title.clone(),
                None => name.clone(),
            });
            spot.drag = Some(sprite_key.clone());
            spot.pic = Some(sprite_key.clone());

            let show_count = expanded && entry.window.is_none() && t.windows.len() > 1;
            let icon_x = if show_count {
                let badge = t.windows.len().to_string();
                let count_size = (12.5 * fs).min(spot_r.h * 0.56);
                let tw = ui.p.measure(&badge, count_size, 600).ceil();
                let gap = 6.0 * s;
                let total = icon + gap + tw;
                let start_x = (r.cx() - total / 2.0).max(spot_r.x + 5.0 * s).round();
                let text_x = start_x + icon + gap;
                let text_w = (spot_r.right() - text_x - 3.0 * s).max(tw + 2.0);
                ui.text(&badge, rect(text_x, r.y, text_w, r.h - 2.0 * s), count_size, 600, if on { c.text } else { c.dim });
                start_x
            } else {
                r.cx() - icon / 2.0
            };
            let icon_rect = rect(icon_x, r.cy() - icon / 2.0 - 1.0 * s, icon, icon);
            let key = st.cfg.bar.icons.get(&t.id).unwrap_or(&t.id);
            let draw = match ui.st.icon(key) {
                Some(b) => Drawn::Icon(b, 1.0),
                None => Drawn::Letter(name),
            };
            ui.out.sprites.push(Sprite { key: sprite_key.clone(), r: icon_rect, draw, magnify: !expanded });
            if open {
                let w = if expanded {
                    if on {
                        18.0
                    } else if entry.window.is_none() && t.windows.len() > 1 {
                        10.0
                    } else {
                        6.0
                    }
                } else if on {
                    16.0
                } else if t.windows.len() > 1 {
                    9.0
                } else {
                    4.0
                } * s;
                let col = if alert {
                    c.warn
                } else if on {
                    c.accent
                } else {
                    c.faint
                };
                let (dot_y, dot_h) = if expanded { (spot_r.bottom() - 3.2 * s, 3.0 * s) } else { (r.bottom() - 6.0 * s, 3.4 * s) };
                ui.out.sprites.push(Sprite { key: format!("dot:{sprite_key}"), r: rect(r.cx() - w / 2.0, dot_y, w, dot_h), draw: Drawn::Dot(col), magnify: false });
            }
        });
    }
    if n < entries.len() {
        f.add_raw(slot, |ui, r| {
            let alert = entries[n..].iter().any(|e| match e.window {
                Some(h) => st.attention.contains(&h),
                None => st.alert(&e.task),
            });
            ui.p.icon(g::MORE, r, 16.0 * s, if alert { c.warn } else { c.dim });
            ui.spot(r.center(start_box.0, start_box.1), tr("More apps"), 11.0 * s, Act::Toggle(What::Widget(Island::Apps)));
        });
    }
    f.gap(5.0);
}

/// What an agent is up to.
pub fn doing(p: Phase) -> &'static str {
    match p {
        Phase::Question => tr("Waiting for your answer"),
        Phase::Approval => tr("Waiting for your permission"),
        Phase::Failed => tr("Stopped by an error"),
        Phase::Done => tr("Finished"),
        Phase::Working | Phase::Idle => tr("At work"),
    }
}
pub fn greeting(st: &State) -> String {
    let hello = match minutes(st.now) / 60 {
        5..=11 => tr("Good morning"),
        12..=17 => tr("Good afternoon"),
        18..=22 => tr("Good evening"),
        _ => tr("Good night"),
    };
    let name = if st.cfg.general.name.is_empty() { st.user.split(' ').next().unwrap_or("") } else { &st.cfg.general.name };
    if name.is_empty() {
        hello.into()
    } else if chinese() {
        format!("{name}，{hello}")
    } else {
        format!("{hello}, {name}")
    }
}
/// The colour of the album cover, if that is wanted and there is one.
pub fn music_color(st: &State) -> Color {
    st.cover.as_ref().and_then(|c| c.2).filter(|_| st.cfg.look.album_colour).unwrap_or(st.pal.accent)
}

/// Where the picture of a screenshot sits in the pill.
pub fn shot_place(st: &State) -> Option<Rect> {
    let p = st.stash.get(st.shot?.id)?.picture?;
    let s = scale(st);
    let shot_h = SHOT_H * s;
    let w = (shot_h * p.w as f32 / p.h.max(1) as f32).clamp(shot_h, 64.0 * s).round();
    Some(rect(SHOT_GAP * s, (height(st) - shot_h) / 2.0, w, shot_h))
}

fn pill(f: &mut Flow, st: &State) {
    let (c, s, fs) = (f.c, f.s, f.fs);
    let h = f.h;
    match st.pill() {
        Pill::Idle => {
            f.gap(18.0);
            f.add(8.0, |ui, r| ui.p.circle(r.cx(), r.cy(), 3.5 * s, c.accent));
            f.gap(9.0);
            f.text(&greeting(st), 13.5, 600, c.text);
            f.gap(20.0);
        }
        Pill::Agents => {
            let list = st.busy_agents();
            let Some(a) = list.first() else { return };
            let waits = a.phase.waits();
            f.gap(11.0);
            f.add(26.0, |ui, r| match st.t3() {
                Some(a) => ui.picture(&IconRef::App(a.id.clone()), r.center(26.0 * s, 26.0 * s)),
                None => ui.p.icon(g::CODE, r, 16.0 * s, c.dim),
            });
            f.gap(10.0);
            let n = list.len() as u64;
            let title = match n {
                1 => a.title.clone(),
                _ if waits => plural(n, "agent waits for you", "agents wait for you"),
                _ => plural(n, "agent at work", "agents at work"),
            };
            let t1 = (13.0 * fs).min(h * 0.42);
            let t2 = (11.5 * fs).min(h * 0.34);
            let w = f.sh.measure(&title, t1, 600, None).0.ceil() + 2.0;
            f.add_raw(w.clamp(60.0 * s, 230.0 * s.max(fs)), |ui, r| {
                if n > 1 {
                    return ui.text(&title, r, (13.0 * fs).min(r.h * 0.65), 600, if waits { c.warn } else { c.text });
                }
                let (top, bot) = two_lines(r, fs);
                ui.text(&title, top, t1, 600, c.text);
                ui.text(doing(a.phase), bot, t2, 400, if waits { c.warn } else { c.dim });
            });
            f.gap(18.0);
        }
        Pill::Media => {
            let Some(t) = &st.track else { return };
            f.gap(8.0);
            f.add(30.0, |ui, r| {
                let r = r.center(30.0 * s, 30.0 * s);
                match &st.cover {
                    Some(k) => ui.p.image(&k.1, r, r.w / 2.0, 1.0),
                    None => ui.picture(&IconRef::App(t.app.clone()), r),
                }
            });
            f.gap(10.0);
            let t1 = if t.artist.is_empty() { (13.0 * fs).min(h * 0.65) } else { (13.0 * fs).min(h * 0.42) };
            let t2 = (11.5 * fs).min(h * 0.34);
            let w = f.sh.measure(&t.title, t1, 600, None).0.max(f.sh.measure(&t.artist, t2, 400, None).0).ceil() + 2.0;
            let shown = w.clamp(60.0 * s, 210.0 * s.max(fs));
            f.add_raw(shown, |ui, r| {
                let full = ui.p.measure(&t.title, t1, 600);
                let (title, artist) = if t.artist.is_empty() {
                    (r, None)
                } else {
                    let (top, bot) = two_lines(r, fs);
                    (top, Some(bot))
                };
                let style = Ui::style(t1, 600, c.text, Align::Left);
                if full > r.w && st.cfg.look.marquee && st.look.animations {
                    ui.out.marquee = Some((title, t.title.clone(), style));
                } else {
                    ui.p.text(&t.title, title, style);
                }
                if let Some(a) = artist {
                    ui.text(&t.artist, a, t2, 400, c.dim);
                }
            });
            f.gap(14.0);
            f.add(26.0, |ui, r| ui.out.wave = Some((r.center(26.0 * s, 20.0 * s), music_color(st))));
            f.gap(16.0);
        }
        Pill::Timer => {
            let Some(t) = &st.timer else { return };
            let left = t.left().as_secs_f32();
            f.gap(10.0);
            f.add(28.0, |ui, r| {
                ui.p.ring(r.cx(), r.cy(), 12.0 * s, 3.0 * s, left / t.total.max(1) as f32, c.accent, c.track);
                ui.p.icon(if t.focus { g::FOCUS } else { g::TIMER }, r, 11.0 * s, c.dim);
            });
            f.gap(10.0);
            f.sized(&countdown(left.ceil() as i64), &countdown(t.total), 15.0, 600, c.text);
            f.gap(8.0);
            f.text(
                if t.paused.is_some() {
                    tr("Paused")
                } else if t.focus {
                    tr("Focus")
                } else {
                    tr("Timer")
                },
                12.5,
                400,
                c.dim,
            );
            f.gap(10.0);
            f.add(30.0, |ui, r| {
                let r = r.center(30.0 * s, 30.0 * s);
                let (gl, l) = if t.paused.is_some() { (g::PLAY, tr("Resume")) } else { (g::PAUSE, tr("Pause")) };
                ui.icon_button(r, gl, l, Act::TimerPause);
            });
            f.gap(8.0);
        }
        Pill::Toast => {
            let Some(Toast { note: n, .. }) = &st.toast else { return };
            f.gap(16.0);
            f.add(32.0, |ui, r| match smooth_core::color::Color::parse(&n.body) {
                _ if !n.aumid.is_empty() || n.face.is_some() => ui.sender(n, r.center(30.0 * s, 30.0 * s)),
                Some(picked) => ui.p.fill(r.center(30.0 * s, 30.0 * s), 9.0 * s, picked),
                None if n.app == smooth_core::APP => super::welcome::mark(ui, r.center(26.0 * s, 26.0 * s)),
                None => ui.p.icon(g::BELL, r, 20.0 * s, c.dim),
            });
            f.gap(13.0);
            let body = n.body.replace('\n', " · ");
            let t1 = (13.0 * fs).min(h * 0.40);
            let t2 = (11.5 * fs).min(h * 0.34);
            let w = f.sh.measure(&n.title, 13.5 * fs, 600, None).0.max(f.sh.measure(&body, 12.5 * fs, 400, None).0).clamp(150.0 * s, 330.0 * s.max(fs)).ceil() + 2.0;
            f.add_raw(w, |ui, r| {
                let (top, bot) = two_lines(r, fs);
                ui.text(if n.title.is_empty() { &n.app } else { &n.title }, top, t1, 600, c.text);
                ui.text(if body.is_empty() { &n.app } else { &body }, bot, t2, 400, c.dim);
            });
            f.gap(8.0);
            f.add(30.0, |ui, r| {
                ui.icon_button(r.center(28.0 * s, 28.0 * s), g::CLOSE, tr("Dismiss"), Act::NoteDismiss(n.id));
            });
            f.gap(12.0);
        }
        Pill::Shot => {
            let Some((shot, item, place)) = st.shot.and_then(|s| Some((s, st.stash.get(s.id)?, shot_place(st)?))) else { return };
            let round = shot_round(st);
            f.gap(SHOT_GAP);
            f.add_raw(place.w, |ui, r| {
                let r = r.center(place.w, place.h);
                match item.face().and_then(|p| st.icon(&format!("{}{p}", crate::icons::BIG))) {
                    Some(b) if !shot.away => {
                        ui.p.image(&b, r, round, 1.0);
                        ui.p.stroke(r, round, 1.0, c.line);
                    }
                    // Its place, until it is there.
                    _ => ui.p.fill(r, round, c.track),
                }
            });
            f.gap(11.0);
            let (title, sub) = (tr("Screenshot"), tr("Drag it anywhere"));
            let t1 = (13.0 * fs).min(h * 0.42);
            let t2 = (11.5 * fs).min(h * 0.34);
            let w = f.sh.measure(title, t1, 600, None).0.max(f.sh.measure(sub, t2, 400, None).0).ceil() + 2.0;
            f.add_raw(w, |ui, r| {
                let (top, bot) = two_lines(r, fs);
                ui.text(title, top, t1, 600, c.text);
                ui.text(sub, bot, t2, 400, c.dim);
            });
            f.gap(20.0);
        }
        Pill::Code => {
            let Some(k) = &st.code else { return };
            f.gap(18.0);
            f.icon(g::KEY, 14.0, c.dim);
            f.gap(9.0);
            f.text(&spaced(&k.digits), 16.0, 600, c.text);
            f.gap(10.0);
            f.icon(if k.copied { g::CHECK } else { g::COPY }, 14.0, if k.copied { c.good } else { c.dim });
            f.gap(18.0);
        }
        Pill::Volume => {
            let v = if st.sound.muted { 0.0 } else { st.sound.volume };
            f.gap(16.0);
            f.icon(volume_glyph(st), 16.0, c.text);
            f.gap(12.0);
            f.add(130.0, |ui, r| {
                let b = rect(r.x, r.cy() - 3.0 * s, r.w, 6.0 * s);
                ui.p.fill(b, 3.0 * s, c.track);
                ui.p.fill(rect(b.x, b.y, (b.w * v).max(if v > 0.0 { 6.0 * s } else { 0.0 }), b.h), 3.0 * s, c.accent);
            });
            f.gap(12.0);
            f.sized(&percent(v), "100%", 13.0, 600, c.text);
            f.gap(16.0);
        }
        Pill::Next(start, title) => {
            let min = (start - st.now + 59) / 60;
            f.gap(16.0);
            f.icon(g::CALENDAR, 15.0, c.accent);
            f.gap(10.0);
            let t1 = (13.0 * fs).min(h * 0.65);
            let w = f.sh.measure(&title, t1, 600, None).0.min(210.0 * s.max(fs)).ceil() + 1.0;
            f.add_raw(w, |ui, r| ui.text(&title, r, t1, 600, c.text));
            f.gap(8.0);
            f.text(&if min > 0 { tr("in {}").replace("{}", &format!("{min} {}", tr("min"))) } else { tr("now").to_string() }, 12.5, 400, c.dim);
            f.gap(18.0);
        }
    }
}

/// `482913` → `482 913`.
pub fn spaced(d: &str) -> String {
    let n = d.chars().count();
    if n < 5 || d.contains(['-', ' ']) {
        return d.into();
    }
    d.chars().take(n / 2).chain([' ']).chain(d.chars().skip(n / 2)).collect()
}

/// A one-time code from a notification.
pub fn code(ui: &mut Ui) {
    let Some(k) = &ui.st.code else { return };
    let c = ui.c;
    let mut a = ui.p.area().inset(22.0, 20.0);
    let mut head = a.cut_top(22.0);
    ui.icon_button(head.cut_right(24.0), g::CLOSE, tr("Close"), Act::Close);
    ui.p.icon(g::KEY, head.cut_left(18.0), 14.0, c.dim);
    head.cut_left(8.0);
    ui.text(&tr("Code from {}").replace("{}", &k.from), head, 13.0, 400, c.dim);
    a.cut_top(16.0);
    let row = a.cut_top(60.0);
    let n = k.digits.chars().count();
    let half = if n >= 5 { n / 2 } else { n };
    let (w, gap, mid) = (((row.w - 16.0) / n as f32 - 6.0).min(48.0), 6.0, 14.0);
    let total = n as f32 * w + (n as f32 - 1.0) * gap + if half < n { mid - gap } else { 0.0 };
    let mut x = row.cx() - total / 2.0;
    for (i, ch) in k.digits.chars().enumerate() {
        let r = rect(x, row.y, w, row.h);
        ui.p.fill(r, 13.0, if k.copied { c.good.alpha(0.22) } else { c.card });
        ui.center(&ch.to_string(), r, 28.0, 600, if k.copied { c.good } else { c.text });
        x += w + if i + 1 == half { mid } else { gap };
    }
    let b = a.cut_bottom(38.0);
    let (gl, l) = if k.copied { (g::CHECK, tr("Copied")) } else { (g::COPY, tr("Copy")) };
    ui.button(b, Some(gl), l, if k.copied { Kind::Normal } else { Kind::Primary }, Act::CopyCode);
}

#[cfg(test)]
mod tests {
    #[test]
    fn show_desktop_is_a_button_without_a_panel() {
        use super::*;
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let st = State::new(Default::default(), look);
        assert!(matches!(whole(&st, Island::ShowDesktop), Some((_, Act::ShowDesktop))));
    }

    #[test]
    fn codes_are_split_in_half() {
        assert_eq!(super::spaced("482913"), "482 913");
        assert_eq!(super::spaced("1234"), "1234");
        assert_eq!(super::spaced("AB-12-CD"), "AB-12-CD");
    }
}
