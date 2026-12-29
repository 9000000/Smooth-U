# Implementation Plan: Bar Size & Screen Edge Distance

> [!NOTE]
> **Target Project**: Smooth U (`f:\MyGithub\Smooth-U`, Rust workspace, Windows 11 x64)
> **Scope**: Strategy & blueprint only (no code modified during `/plan`).
> **DNA Compliance**: Verified against [docs/DESIGN.md](docs/DESIGN.md) and [CONTRIBUTING.md](CONTRIBUTING.md).

---

## 1. Goals & Confirmed Requirements

Add two independent, live-preview customization controls to **Settings → Bar** (`Cài đặt → Thanh ứng dụng`):

1. **Bar Size (`bar.height`)** — Scale the height and proportional contents of **all islands on the main floating bar** (`Apps`, `Pill`, `Status`, `Tray`, `ShowDesktop`, and all widget islands) **without** scaling popovers, menus, Start, or Settings (which remain controlled by `General → Size`).
   - Range: `32..=64 px` (DIPs), integer steps, default `40 px` (`scale = height / 40.0`, i.e. `0.80×` to `1.60×`).
   - Preserves existing `App icon size` (`bar.icon_size`) slider for fine-tuning, with dynamic bounds derived from bar height (`min = (height * 0.4).round().clamp(12.0, 16.0)`, `max = (height * 0.8).round()`; at default `40 px`, bounds remain the exact legacy `16..=32 px`).
   - Scrubbing the Bar Size slider scales `icon_size` proportionally from the drag-start ratio (no cumulative rounding drift), while manual drags of `App icon size` adjust icons independently within the current bounds.
   - `Compact status bar` remains independent (`h = 34 px`, `scale = 1.0`).

2. **Distance from Screen Edge (`bar.edge_inset`)** — Control the vertical distance between the main bar and its active screen edge (`Bottom` or `Top`).
   - Range: `0..=48 px` (DIPs), integer steps, default `11 px` (matches the current `MARGIN + 3.0 = 11.0`, so existing installations have zero visual shift on upgrade).
   - Supports `0 px` for flush-edge docking and up to `48 px` for elevated floating placement.

3. **Full Ecosystem Synchronization** — Changing bar height or edge distance automatically updates:
   - Reserved desktop work area (`AppBar` strip) when `Keep space for the bar` is enabled.
   - `Hide::Covered` window-overlap detection rectangle (`Overlay::area`), auto-hide pointer leave radius (`App::near`), and hide/reveal slide-out distance (`Overlay::carry`).
   - Anchored popovers, Start menu, floating panels, tooltips, right-click menus, and maximum panel heights on compact/high-DPI screens.
   - App icon magnification lens reach (`Lens::attach`), glass overflow clip (`Glass::reach`), and high-DPI icon raster resolution (`icons::SIZE`).

---

## 2. Risks & Architectural Constraints

> [!IMPORTANT]
> **Do NOT change `Overlay.scale` for Bar Size.**
> `Overlay.scale` (`m.scale * general.size.factor()`) governs the entire monitor's logical coordinate space, hit testing (`Overlay::hit`), UIA bounds (`uia::publish`), and in-place island-to-panel morphing (`Island::Pill` → `What::Home`, `Island::Status` → `What::Clock` / `What::Quick`). Scaling bar islands in DIP-space inside `views::bar` + `layout` keeps panels at standard size and avoids destroying/recreating overlay windows (`App::start_over`) during slider drags.

> [!WARNING]
> **Avoid blocking or flooding Explorer with `SHAppBarMessage`.**
> Updating `Overlay::reserve` sends `ABM_SETPOS` on the `taskbar` worker thread. Calling it on every mouse-move event while dragging a slider would queue dozens of Explorer IPC calls and make maximized windows jitter. Debounce AppBar strip updates via a one-shot `Tick::Reserve` (~120 ms) and commit cleanly after drag settles.

> [!WARNING]
> **Hidden coupling in auto-hide & offscreen animations.**
> Three hardcoded constants currently assume `INSET = 11` and `H = 40`:
> - `App::near()` uses `80.0 * s.scale` (would auto-hide the bar while hovering its upper half when `inset + height > 80`).
> - `Overlay::carry()` uses `dy = ±76.0 * self.scale` (would leave part of a tall/elevated bar visible on screen when auto-hidden).
> - `layout::popover()` uses `MARGIN + pill_height + gap` instead of `inset + pill_height + gap` (would overlap the bar when `edge_inset > 11`).
> All three MUST switch to dynamic formulas derived from `layout::inset(st)` and `bar::height(st)` / `bar::pill_height(st)`.

> [!IMPORTANT]
> **Strict i18n catalog parity enforced by tests.**
> `crates/core/src/i18n.rs::catalogs_are_whole` and `crates/shell/src/search.rs::everything_has_a_translation` fail CI if any `tr("...")` string is missing from even one of the 15 non-English files in `crates/core/src/lang/`.
> - `"Distance from edge"` already exists in all 15 catalogs and can be reused directly.
> - `"Bar size"` (and any new subtitle, if added) must be added to all 15 files (`cs`, `de`, `es`, `fr`, `it`, `hu`, `pl`, `pt`, `vi`, `tr`, `ru`, `ja`, `zh-cn`, `zh-tw`, `ko`).

---

## 3. Architecture & Dependency Chain

```mermaid
flowchart TD
    A["Phase 1: smooth-core\nConfig fields, bounds, proportional icon math & repair()"]
    B["Phase 2: smooth-shell / layout & views::bar\nDynamic inset/strip, Flow scaling, all islands, panel max-heights"]
    C["Phase 3: smooth-shell / overlay, surface & app\nDebounced AppBar reserve, auto-hide reach, carry dy, lens/glass reach, icon px"]
    D["Phase 4: smooth-shell / state, input & settings UI\nSlide variants, drag-anchor scaling, Page::Bar sliders"]
    E["Phase 5: smooth-core / i18n\nTranslate new labels across all 15 lang/*.txt catalogs"]
    F["Phase 6: Verification\nUnit tests, cargo clippy/fmt, --render visual diff, live desktop QA"]

    A --> B
    A --> D
    B --> C
    B --> D
    C --> D
    D --> E
    E --> F
    C --> F
```

### Coordinate & Formula Invariants (Backward Compatibility Check)

| Quantity | Legacy Constant | New Formula | At Default (`height=40`, `edge_inset=11`) | At Min (`32`, `0`) | At Max (`64`, `48`) |
| --- | --- | --- | --- | --- | --- |
| Bar scale (`s`) | `1.0` | `bar.height / 40.0` | `1.0` | `0.8` | `1.6` |
| Edge inset | `INSET = 11.0` | `f32::from(bar.edge_inset)` | `11.0` | `0.0` | `48.0` |
| App icon bounds | `16.0..=32.0` | `min = (h*0.4).round().clamp(12, 16)`<br>`max = (h*0.8).round()` | `16.0..=32.0` | `13.0..=26.0` | `16.0..=51.0` |
| App slot width | `SLOT = 42.0` | `(42.0 * s).max(icon_size + 10.0 * s).round()` | `42.0` | `34.0`–`35.0` | `67.0`–`68.0` |
| Toast pill height | `62.0` | `(62.0 * s).round()` | `62.0` | `50.0` | `99.0` |
| Reserved strip | `STRIP = 58.0` | `inset + height + MARGIN - 1.0` | `58.0` | `39.0` | `119.0` |
| Auto-hide `near()` | `80.0` | `(inset + height + 29.0).max(80.0)` | `80.0` | `80.0` | `141.0` |
| Slide-out `carry()` | `76.0` | `(inset + pill_height + 25.0).max(76.0)` | `76.0` | `76.0` | `137.0` (172 toast) |

---

## 4. Phase-by-Phase Implementation Breakdown

### Phase 1 — Core Configuration & Pure Geometry Math (`crates/core`)

**Files**:
- [crates/core/src/config.rs](crates/core/src/config.rs)

**Changes**:
1. Add fields to `Bar` (with `#[serde(default)]` for seamless upgrade from older `config.toml`):
   - `pub height: f32` (default `Bar::HEIGHT_DEFAULT = 40.0`)
   - `pub edge_inset: u8` (default `Bar::EDGE_INSET_DEFAULT = 11`)
2. Add constants & pure helper methods on `Bar`:
   - `HEIGHT_DEFAULT = 40.0`, `HEIGHT_MIN = 32.0`, `HEIGHT_MAX = 64.0`
   - `EDGE_INSET_DEFAULT = 11`, `EDGE_INSET_MIN = 0`, `EDGE_INSET_MAX = 48`
   - `pub fn scale(&self) -> f32` (`self.height / Self::HEIGHT_DEFAULT`)
   - `pub fn icon_size_bounds(&self) -> (f32, f32)`
   - `pub fn set_height(&mut self, height: f32, anchor: Option<(f32, f32)>)` — clamps/rounds `height`, scales `icon_size` proportionally from `anchor.unwrap_or((self.height, self.icon_size))`, and clamps `icon_size` into the new `icon_size_bounds()`.
3. Update `Config::repair()`:
   - Clamp & round `self.bar.height` (falling back to `40.0` if non-finite).
   - Clamp `self.bar.edge_inset` to `..=Bar::EDGE_INSET_MAX`.
   - Clamp & round `self.bar.icon_size` using `self.bar.icon_size_bounds()` (computed *after* repairing `height`).
4. Add unit tests in `config::tests`:
   - Legacy TOML without `height`/`edge_inset` parses to `(40.0, 11)` and keeps existing `icon_size`.
   - Out-of-range / NaN values clamp cleanly; `icon_size` clamps when `height` shrinks.
   - `set_height` with drag anchor preserves exact ratio without drift across repeated back-and-forth updates.
   - Full TOML serialize/parse round-trip.

---

### Phase 2 — Dynamic Bar Rendering & Layout (`crates/shell`)

**Files**:
- [crates/shell/src/views/bar.rs](crates/shell/src/views/bar.rs)
- [crates/shell/src/views/charge.rs](crates/shell/src/views/charge.rs)
- [crates/shell/src/views/quick.rs](crates/shell/src/views/quick.rs)
- [crates/shell/src/views/mod.rs](crates/shell/src/views/mod.rs)
- [crates/shell/src/layout.rs](crates/shell/src/layout.rs)
- [crates/shell/src/views/start.rs](crates/shell/src/views/start.rs)
- [crates/shell/src/views/widgets.rs](crates/shell/src/views/widgets.rs)
- [crates/shell/src/views/home.rs](crates/shell/src/views/home.rs)
- [crates/shell/src/views/clips.rs](crates/shell/src/views/clips.rs)
- [crates/shell/src/views/update.rs](crates/shell/src/views/update.rs)

**Changes**:
1. **`views/bar.rs`**:
   - Keep `pub const H: f32 = 40.0;` (base height) and add `pub fn height(st: &State) -> f32`, `pub fn scale(st: &State) -> f32`, `pub fn slot(st: &State) -> f32`.
   - Update `pill_height(st)` and `shot_place(st)` (+ `shot_round(st)`) to scale with `scale(st)`.
   - Add `pub(super) s: f32` to `Flow` (`scale(st)` for main bar islands; `1.0` for `compact_size` / `compact` so Compact bar stays independent).
   - Update `Flow` helpers:
     - `gap(w)` multiplies by `self.s`.
     - `add(w, f)` multiplies `w` by `self.s`; add `add_raw(w, f)` for already-scaled widths (`slot`, measured text).
     - `sized(...)` and `icon(...)` scale font/glyph sizes by `self.s`.
   - Scale all internal island geometry by `s = f.s`:
     - `Island::Apps`: use `slot = slot(st)` via `add_raw`, scale button hit boxes, icon vertical offset (`-1.0 * s`), active indicator dot width/height/bottom offset (`r.bottom() - 6.0 * s`), Start/More icons & glow radii.
     - `Island::Status`: scale chunk vertical insets (`4.0 * s`), glow (`16.0 * s`), input language/mode text & icon sizes.
     - `Island::ShowDesktop`: square `height(st) × height(st)`, icon `18.0 * s`.
     - `Island::Tray`: tile `32.0 * s`, `+N` slot `36.0 * s`, max visible slot budget divides by `32.0 * s`.
     - `Island::Memory` / `Cpu` / `Disk` / `Network`: `ringed` scales radius (`11.0 * s`), stroke (`2.4 * s`), inner glyph (`10.0 * s`); CPU chart vertical margins (`11.0 * s`) and stroke (`1.6 * s`).
     - `Island::Ai`: scale concentric/inline rings, strokes, and padding.
     - `Island::Github`: scale 7-day heatmap squares (`10.0 * s`, radius `3.0 * s`, gap `3.0 * s`).
     - `Island::ScreenTime`: scale app icons (`20.0 * s`).
     - `Island::Wallpaper`: scale horizontal padding (`5.0 * s`) and preview inset (`5.0 * s`).
     - `Island::Pill`: scale Idle dot, Agents/Media/Toast/Shot icons, two-line text offsets/heights/clamps, Media wave rect, Timer ring/pause button, Volume bar width/thickness.
2. **`views/charge.rs`**:
   - Update `charge_rings` to scale `GAUGE`, `GAUGE_GAP`, and fallback icon size (`17.0 * f.s`) using `f.s`.
3. **`views/quick.rs`**:
   - Update `tray_icon(ui, i, q)` to size the icon relative to `q` (`let icon = (q.h * 0.5).round(); q.center(icon, icon)` — remains exact `16.0` for `32×32` in Quick Settings, and scales cleanly on the bar).
4. **`views/mod.rs`**:
   - Update `radius(w, h)` so regular bar islands stay true pills (`h / 2.0`) even when `height > 48` (keeping `ShowDesktop` circular at `64×64`), while tall `Pill::Toast` retains rounded-rectangle proportions (`(h / 2.0).min(24.0 * bar_scale)` or checking height vs `bar::height`). Pass `&State` or compute cleanly in `views::radius(st, w, h)` / `Surface::shape`.
5. **`layout.rs`**:
   - Replace `const INSET` and `pub const STRIP` with `pub fn inset(st: &State) -> f32` and `pub fn strip(st: &State) -> f32`.
   - Update `islands()` to use `bar::slot(st)`, `10.0 * bar::scale(st)` app pad, `bar::height(st)`, and `inset(st)`.
   - Fix `popover()` to anchor from `inset(st) + bar::pill_height(st) + gap` (scaling magnification gap dynamically with `st.cfg.bar.icon_size` when `magnify` is on).
   - Update `above()` and `at()` to use `inset(st)`, `bar::height(st)`, and `strip(st)`.
6. **Panel max-height guards (`start.rs`, `widgets.rs`, `home.rs`, `quick.rs`, `clips.rs`, `update.rs`)**:
   - Replace hardcoded `82.0` / `90.0` / `24.0` screen-height deductions with `layout::strip(st) + 24.0`, `layout::strip(st) + 32.0`, and `layout::inset(st) + layout::MARGIN + 5.0` so panels never clip off-screen or collide with an elevated/tall bar on 768p or high-DPI displays.

---

### Phase 3 — Overlay, Surface Sprites, AppBar Reservation & Auto-Hide (`crates/shell`)

**Files**:
- [crates/shell/src/overlay.rs](crates/shell/src/overlay.rs)
- [crates/shell/src/surface.rs](crates/shell/src/surface.rs)
- [crates/shell/src/app.rs](crates/shell/src/app.rs)
- [crates/shell/src/render.rs](crates/shell/src/render.rs)

**Changes**:
1. **`overlay.rs`**:
   - `reserve()` and `check_strip()`: use `layout::strip(st)` instead of `layout::STRIP`.
   - `area()`: use `layout::strip(st)` for `Hide::Covered` window reach detection.
   - `carry()`: compute offscreen travel `dy` from `(layout::inset(st) + views::bar::pill_height(st) + 25.0).max(76.0) * self.scale`.
   - `refresh()` tooltip offset for magnified apps (`What::Tip(_)`): scale extra clearance with `(st.cfg.bar.icon_size * 0.4).ceil()` so magnified icons never cover hover tooltips.
   - `fly()`: scale `SHOT_ROUND` by `views::bar::scale(st)` for screenshot flight animation.
   - Confirm `to_the_edge()` and `mask()` continue extending hit targets from island center to the screen edge (preserving Fitts's Law & auto-hide edge reveal seamlessly at `0..=48 px`).
2. **`surface.rs`**:
   - Scale `ABOVE` (`glass.reach((ABOVE * bar_scale * cx.scale).round())`) in both `Surface::new` and `Surface::redo` so magnified/hopping large icons are never clipped by the glass container.
   - In `Page::sprites`:
     - Trigger sprite repaint when `live.sprite.r.h != s.r.h` as well as `r.w` / `draw`.
     - Update `SetCenterPoint` when sprite dimensions change (live smooth resize during slider drag).
     - Scale `lens.attach` reach radius to `92.0 * bar_scale * k` so magnification wave spans ~2.2 slots at any bar size.
3. **`app.rs`**:
   - Add `Tick::Reserve` to `Tick` enum; handle it by running `self.reserve(); self.look_around();`.
   - Update `App::near()` to `(layout::inset(&self.st) + views::bar::height(&self.st) + 29.0).max(80.0) * s.scale`.
   - Update `App::set()`:
     - When `was.bar.height != now.bar.height || was.bar.edge_inset != now.bar.edge_inset`:
       - Schedule `self.later(Tick::Reserve, 120)` (debounced AppBar work-area update + `look_around()`).
       - If `was.bar.height != now.bar.height`: schedule `self.later(Tick::Restyle, 70)` (updates `glass.reach`, `lens.attach`, and checks icon raster size bucket) without calling `start_over()`.
       - Keep `was.bar.icon_size != now.bar.icon_size` coalesced via `self.later(Tick::Restyle, 70)` so dragging `App icon size` is also flicker-free.
   - Update `icons::SIZE` calculation in `build()` / icon-refresh helper: scale pixel target (`64` / `96` / `128`) based on `max_scale * (bar.icon_size * 1.4).max(32.0)` so 45–51 px icons stay crisp when magnified.
4. **`render.rs`**:
   - Compute `bar` offscreen canvas height dynamically (`(layout::inset(st) + views::bar::pill_height(st) + 80.0).max(130.0)`) so `--render bar` renders tall/elevated bars without clipping.

---

### Phase 4 — State, Slider Input & Settings UI (`crates/shell`)

**Files**:
- [crates/shell/src/state.rs](crates/shell/src/state.rs)
- [crates/shell/src/input.rs](crates/shell/src/input.rs)
- [crates/shell/src/views/settings.rs](crates/shell/src/views/settings.rs)

**Changes**:
1. **`state.rs`**:
   - Add `Slide::BarHeight(f32, f32)` (carries `(initial_height, initial_icon_size)` from drag start) and `Slide::BarInset`.
2. **`input.rs`**:
   - Include `Slide::BarHeight(..) | Slide::BarInset | Slide::IconSize` in the `Grab::Slide` pointer-up final-commit match arm (line ~525) so coalesced moves commit the exact drop position.
   - Handle in `slide_to`:
     - `Slide::BarHeight(base_h, base_icon)` → computes `h = (Bar::HEIGHT_MIN + (Bar::HEIGHT_MAX - Bar::HEIGHT_MIN) * v).round()` and calls `c.bar.set_height(h, Some((*base_h, *base_icon)))`.
     - `Slide::BarInset` → `c.bar.edge_inset = (v * f32::from(Bar::EDGE_INSET_MAX)).round() as u8`.
     - `Slide::IconSize` → uses dynamic `c.bar.icon_size_bounds()` instead of fixed `ICON_SIZE_MIN..=ICON_SIZE_MAX`.
3. **`views/settings.rs`** (`Page::Bar`):
   - Under `Position` (right after `Place on the screen`):
     - **`Bar size`** row: slider (`32..=64 px`) + `"{} px"` right-aligned readout using `Slide::BarHeight(cfg.bar.height, cfg.bar.icon_size)`.
     - **`Distance from edge`** row: slider (`0..=48 px`) + `"{} px"` right-aligned readout using `Slide::BarInset`.
   - Under `Apps`:
     - Update existing **`App icon size`** row to normalize the slider position against `cfg.bar.icon_size_bounds()` and display the live `"{} px"` value.
   - Keep slider track width and readout width consistent across all three rows (`250.0` ctl width, `132.0` slider, `58.0` readout — matching existing `App icon size` layout and safe for wide `de`/`ru` labels).

---

### Phase 5 — Localization (`crates/core/src/lang`)

**Files** (all 15 non-English catalogs):
- `cs.txt`, `de.txt`, `es.txt`, `fr.txt`, `it.txt`, `hu.txt`, `pl.txt`, `pt.txt`, `vi.txt`, `tr.txt`, `ru.txt`, `ja.txt`, `zh-cn.txt`, `zh-tw.txt`, `ko.txt`

**Changes**:
- Reuse existing key `"Distance from edge"` (already present in all 15 files; `vi`: `Khoảng cách đến cạnh`).
- Add new key `"Bar size"` to all 15 files (e.g. `vi`: `Kích thước thanh ứng dụng`, `zh-cn`: `悬浮栏大小`, `zh-tw`: `懸浮列大小`, `de`: `Leistengröße`, `ru`: `Размер панели`, etc.).
- Verify zero missing or duplicate keys via `cargo test -p smooth-core` and `cargo test -p smooth-shell`.

---

## 5. Verification Plan

### Automated Verification

1. **Formatting & Lints**:
   ```powershell
   cargo fmt --all -- --check
   cargo clippy --workspace --all-targets
   ```
2. **Full Workspace Tests**:
   ```powershell
   cargo test --workspace
   ```
   Including new/updated tests:
   - `smooth-core::config::tests`: defaults, upgrade compatibility, bounds clamping (`height`, `edge_inset`, dependent `icon_size`), `set_height` drift-free proportional scaling, TOML round-trip.
   - `smooth-core::i18n::tests::catalogs_are_whole` & `smooth-shell::search::tests::everything_has_a_translation`: confirm all 15 catalogs match and cover every `tr(...)` string.
   - `smooth-shell::layout::tests`:
     - Bar island placement at `height ∈ {32, 40, 64}` and `edge_inset ∈ {0, 11, 48}` on both `Edge::Bottom` and `Edge::Top`.
     - Popovers (`popover`, `above`, `at`) clear the bar by at least `10 px` across all `(height, edge_inset)` combinations and monitor sizes (`800×600`, `1366×768`, `1920×1080`, `1080×1920`).
     - `strip(st)` matches expected reserved height.
     - `ShowDesktop` remains circular (`r.w == r.h == bar::height(st)`) and docks at corner.
   - `smooth-shell::render::tests`: verify `Settings(Page::Bar)` renders both new sliders and `bar` renders cleanly at extreme sizes without text truncation (`gfx.shared.cut().is_empty()`).

### Visual Offscreen Rendering Checks (`--render`)

Build with `cargo build -p smooth-shell --profile fast` and render:
- `target\fast\smooth.exe --render settings-bar settings-bar-en.png` (dark & `light`)
- `target\fast\smooth.exe --render settings-bar settings-bar-vi.png vi`
- `target\fast\smooth.exe --render settings-bar settings-bar-de.png de` (check for zero `does not fit:` warnings!)
- `target\fast\smooth.exe --render settings-bar settings-bar-ru.png ru` (check for zero `does not fit:` warnings!)
- `target\fast\smooth.exe --render bar bar-default.png`

### Manual Runtime QA Checklist (Windows 11)

- [ ] **Live Bar Size drag (`32 px` → `64 px` → `32 px`)**: Settings stays open without flicker; all islands (`Apps`, `Pill`, `Status`, `Tray`, `ShowDesktop`, `CPU/RAM/Disk/AI/Charge`) scale smoothly and stay legible; `App icon size` moves proportionally and snaps back cleanly without drift; panels/Start/Settings remain unchanged in scale.
- [ ] **Independent App Icon Size drag**: At `height = 32 px` bounds are `13..26 px`; at `height = 40 px` bounds are `16..32 px`; at `height = 64 px` bounds are `16..51 px`; icons never overlap active window dots or clip under magnification.
- [ ] **Edge Distance drag (`0 px` → `48 px`)**: At `0 px` the bar sits flush with the bottom/top edge; at `48 px` it floats cleanly on both `Bottom` and `Top` edges; right-click menus, Start, floating panels, and hover tooltips never overlap the bar.
- [ ] **Keep space for the bar (`reserve_space = true`)**: Maximized windows adjust their bottom/top edge cleanly once slider drag settles (no Explorer lag during drag) and restore properly on quit / `smooth --restore`.
- [ ] **Auto-hide (`Hide::Always` & `Hide::Covered`)**: At `height = 64, edge_inset = 48`, hovering anywhere on the bar keeps it open (`App::near`), moving away slides it completely off-screen (`Overlay::carry`), and `Hide::Covered` triggers accurately when a window reaches the elevated bar.
- [ ] **Liquid Glass & Shadow**: Check `Look → Background = Liquid` and `Live` at `32 px` and `64 px` heights and `0 px` inset for crisp rims, shadows, and zero visual artifacts.
- [ ] **Idle CPU Check**: After settling, confirm CPU usage returns to 0% (`GetMessageW` idle invariant).
