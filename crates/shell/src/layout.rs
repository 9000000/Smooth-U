//! Where the islands of one screen go.
use crate::state::State;
use crate::ui::Ctx;
use crate::views::bar;
use smooth_compose::painter::Shared;
use smooth_core::config::{AppButtons, Edge, Island};
use smooth_core::layout::{fit_app_buttons, grow, row, Item, Placed};
use smooth_core::{rect, Rect};
use std::cmp::Ordering;

pub const GAP: f32 = 8.0;
pub const MARGIN: f32 = 8.0;

pub fn inset(st: &State) -> f32 {
    f32::from(st.cfg.bar.edge_inset)
}
/// The strip kept free for the bar.
pub fn strip(st: &State) -> f32 {
    inset(st) + bar::height(st) + MARGIN - 1.0
}

/// Places in units of the interface, on a screen of `w`×`h` such units. Fills in `ctx.apps`.
/// `grown`: an island that has turned into a panel of that size; the others make room for it.
pub fn islands(st: &State, sh: &Shared, ctx: &mut Ctx, grown: Option<(Island, (f32, f32))>) -> Vec<(Island, Rect)> {
    let order = &st.cfg.bar.order;
    let mid = order.iter().position(|i| *i == Island::Pill).unwrap_or(0);
    let mut items: Vec<_> = order.iter().map(|i| Item { kind: *i, w: if *i == Island::Apps { 0.0 } else { bar::size(st, sh, *ctx, *i).0 } }).collect();
    // Keep the user's position in the order even when all favourite apps are closed.
    items.retain(|i| i.kind != Island::Tray || i.w > 0.0);
    // The apps take what the others leave.
    let mode = st.cfg.bar.app_buttons;
    let slot = bar::slot(st);
    let pad = 10.0 * bar::scale(st);
    let (wide_min, wide_max) = if mode == AppButtons::Icons { (slot, slot) } else { bar::wide_bounds(st) };
    let grouped_entries = bar::app_entries(st, ctx.monitor, true);
    let grouped_open: Vec<bool> = grouped_entries.iter().map(bar::AppEntry::open).collect();
    let split_entries = (mode == AppButtons::Split).then(|| bar::app_entries(st, ctx.monitor, false));
    let split_open: Option<Vec<bool>> = split_entries.as_ref().map(|e| e.iter().map(bar::AppEntry::open).collect());
    loop {
        let others: f32 = items.iter().filter(|i| i.kind != Island::Apps).map(|i| i.w + GAP).sum();
        let (least, room) = (pad + slot, ctx.w - MARGIN * 2.0 - others);
        if let Some(open) = &split_open {
            let fit = fit_app_buttons(open, slot, wide_max, wide_min, least, room);
            if !fit.overflow && fit.wide >= wide_min {
                ctx.apps = fit.count;
                ctx.app_wide = fit.wide;
                ctx.app_grouped = false;
                break;
            }
        }
        let fit = fit_app_buttons(&grouped_open, slot, wide_max, wide_min, least, room);
        ctx.apps = fit.count;
        ctx.app_wide = fit.wide;
        ctx.app_grouped = mode == AppButtons::Split;
        if ctx.apps >= grouped_open.len().min(4) && room >= least {
            break;
        }
        // Too tight: apps matter more than the widgets, and those furthest from the pill go first.
        let far = |i: &Item<Island>| order.iter().position(|o| *o == i.kind).unwrap_or(mid).abs_diff(mid);
        let Some(out) = items.iter().filter(|i| !i.kind.fixed()).max_by_key(|i| far(i)).map(|i| i.kind) else { break };
        items.retain(|i| i.kind != out);
    }
    for i in items.iter_mut().filter(|i| i.kind == Island::Apps) {
        i.w = bar::size(st, sh, *ctx, Island::Apps).0;
    }
    // At the end of the row, the button for the desktop goes to the corner, where Windows has its own. The rest stays in the middle.
    let corner = items.pop_if(|i| st.cfg.bar.positions.is_empty() && i.kind == Island::ShowDesktop).map(|i| Placed { kind: i.kind, x: (ctx.w - MARGIN - i.w).floor(), w: i.w });
    let mut placed = row(&items, ctx.w, GAP);
    if !st.cfg.bar.positions.is_empty() {
        let occupied = items.iter().map(|i| i.w).sum::<f32>() + GAP * items.len().saturating_sub(1) as f32;
        let free = (ctx.w - MARGIN * 2.0 - occupied).max(0.0);
        let mut left = MARGIN;
        for p in &mut placed {
            p.x = left + (free * st.cfg.bar.position(p.kind) as f32 / 100.0).round();
            left += p.w + GAP;
        }
    }
    let corner = corner.filter(|c| {
        let room = placed.last().is_none_or(|p| p.x + p.w + GAP <= c.x);
        if !room {
            items.push(Item { kind: c.kind, w: c.w });
            placed = row(&items, ctx.w, GAP);
        }
        room
    });
    if let Some((i, s)) = grown {
        // A panel stays over its island, and one from the side opens away from the pill.
        let at = order.iter().position(|o| *o == i).unwrap_or(mid);
        let hold = match at.cmp(&mid) {
            Ordering::Less => 1.0,
            Ordering::Equal => 0.5,
            Ordering::Greater => 0.0,
        };
        placed = grow(&placed, i, s.0, hold, ctx.w, GAP, MARGIN);
    }
    // Like everything next to a panel, it leaves when there is no room for both.
    placed.extend(corner.filter(|c| placed.last().is_none_or(|p| p.x + p.w + GAP <= c.x)));
    let bottom = st.cfg.bar.edge == Edge::Bottom;
    let edge_inset = inset(st);
    let bar_h = bar::height(st);
    let place = |p: Placed<Island>| {
        let h = match grown {
            Some((i, s)) if i == p.kind => s.1,
            _ if p.kind == Island::Pill => bar::pill_height(st),
            _ => bar_h,
        };
        // Panels grow away from the edge.
        (p.kind, rect(p.x, if bottom { ctx.h - edge_inset - h } else { edge_inset }, p.w, h))
    };
    placed.into_iter().map(place).collect()
}

/// Keep the whole row clear, even when a notification makes the pill taller.
pub fn popover(st: &State, ctx: Ctx, from: Rect, size: (f32, f32)) -> Rect {
    let mag = if st.cfg.bar.magnify { (st.cfg.bar.icon_size * 0.4).ceil().max(6.0) } else { 0.0 };
    let gap = 10.0 + mag;
    let top = inset(st) + bar::pill_height(st) + gap;
    let w = size.0.min((ctx.w - 2.0 * MARGIN).max(1.0));
    let h = size.1.min((ctx.h - top - MARGIN).max(1.0));
    let x = (from.cx() - w / 2.0).clamp(MARGIN, (ctx.w - w - MARGIN).max(MARGIN));
    let y = if st.cfg.bar.edge == Edge::Bottom { ctx.h - top - h } else { top };
    rect(x, y, w, h)
}

/// A panel of size `s` that floats next to `from`, away from the edge.
pub fn above(st: &State, ctx: Ctx, from: Rect, s: (f32, f32), gap: f32) -> Rect {
    let x = (from.cx() - s.0 / 2.0).clamp(MARGIN, (ctx.w - s.0 - MARGIN).max(MARGIN));
    let clear = inset(st) + bar::height(st);
    let bottom = ctx.h - clear;
    let y = if st.cfg.bar.edge == Edge::Bottom { from.y.min(bottom) - gap - s.1 } else { from.bottom().max(clear) + gap };
    rect(x, y.clamp(MARGIN, (ctx.h - s.1 - MARGIN).max(MARGIN)), s.0, s.1)
}
/// A menu at a point: beside the pointer, or next to the bar, never off the screen.
pub fn at(st: &State, ctx: Ctx, x: f32, y: f32, s: (f32, f32)) -> Rect {
    let bottom = st.cfg.bar.edge == Edge::Bottom;
    let clear = strip(st);
    if if bottom { y > ctx.h - clear } else { y < clear } {
        return above(st, ctx, rect(x, if bottom { ctx.h - clear } else { clear }, 0.0, 0.0), s, 4.0);
    }
    let top = if y + s.1 > ctx.h - MARGIN { y - s.1 } else { y };
    rect(x.clamp(MARGIN, (ctx.w - s.0 - MARGIN).max(MARGIN)), top.clamp(MARGIN, (ctx.h - s.1 - MARGIN).max(MARGIN)), s.0, s.1)
}
pub fn middle(ctx: Ctx, s: (f32, f32)) -> Rect {
    rect(((ctx.w - s.0) / 2.0).round(), ((ctx.h - s.1) / 2.0 - 12.0).max(MARGIN).round(), s.0, s.1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_compose::Gfx;
    fn screen(w: f32, h: f32) -> (Ctx, State) {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        (Ctx { w, h, ..Default::default() }, State::new(Default::default(), look))
    }
    fn shared() -> Shared {
        Gfx::fonts().unwrap()
    }
    #[test]
    fn custom_positions_respect_edges_gaps_and_expanded_panels() {
        let sh = shared();
        for w in [800.0, 1080.0, 1920.0] {
            let (mut ctx, mut st) = screen(w, 900.0);
            st.cfg.bar.order = vec![Island::Status, Island::Pill, Island::Apps];
            st.cfg.bar.position_island(Island::Status, 0);
            st.cfg.bar.position_island(Island::Apps, 100);
            for grown in [None, Some((Island::Pill, (450., 560.)))] {
                let v = islands(&st, &sh, &mut ctx, grown);
                if grown.is_none() || w > 1500.0 {
                    assert_eq!(v[0].1.x, MARGIN);
                    assert!((v.last().unwrap().1.right() - (w - MARGIN)).abs() < 1.);
                }
                assert!(v.windows(2).all(|p| p[0].1.right() + GAP <= p[1].1.x));
            }
        }
    }
    #[test]
    fn tray_only_takes_space_for_visible_pins() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        let original = islands(&st, &sh, &mut ctx, None);
        st.cfg.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(islands(&st, &sh, &mut ctx, None), original);
        let mut icon = smooth_platform::tray::Icon::default();
        icon.pin_key = "app:chat:1".into();
        icon.image = Some(smooth_platform::image::Pixels { w: 1, h: 1, bgra: vec![255; 4] }.into());
        st.tray.push(icon);
        let shown = islands(&st, &sh, &mut ctx, None);
        assert!(shown.iter().any(|(i, r)| *i == Island::Tray && r.w > 0.0));
        st.tray[0].hidden = true;
        assert_eq!(islands(&st, &sh, &mut ctx, None), original);
        st.tray[0].hidden = false;
        assert_eq!(islands(&st, &sh, &mut ctx, None), shown);
        for i in 2..=30 {
            let mut other = st.tray[0].clone();
            other.pin_key = format!("app:chat:{i}");
            st.cfg.bar.toggle_tray_pin(&other.pin_key);
            st.tray.push(other);
        }
        let width = bar::size(&st, &sh, ctx, Island::Tray).0;
        assert!(width > 42.0 && width <= ctx.w * 0.2);
    }

    #[test]
    fn tray_chevron_and_show_all_layout() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        // Unpinned icons still show Island::Tray with the overflow chevron button.
        let make = |k: &str| {
            let mut icon = smooth_platform::tray::Icon::default();
            icon.pin_key = k.into();
            icon.image = Some(smooth_platform::image::Pixels { w: 1, h: 1, bgra: vec![255; 4] }.into());
            icon
        };
        st.tray = vec![make("app:a:1"), make("app:b:1"), make("app:c:1")];
        let chevron_only = islands(&st, &sh, &mut ctx, None);
        let tray_rect = chevron_only.iter().find(|(i, _)| *i == Island::Tray).map(|(_, r)| *r);
        assert!(tray_rect.is_some_and(|r| r.w > 24.0 && r.w < 50.0));
        // Enabling show_all puts all 3 icons on the bar (chevron remains while keyboard switcher lives in hidden tray).
        st.cfg.bar.set_tray_show_all(true);
        let all_shown = islands(&st, &sh, &mut ctx, None);
        let all_rect = all_shown.iter().find(|(i, _)| *i == Island::Tray).map(|(_, r)| *r).unwrap();
        assert!(all_rect.w > tray_rect.unwrap().w + 50.0);

        // Moving input language to Bar or Off hides the chevron when no icons overflow.
        st.cfg.bar.input_language = smooth_core::config::InputLanguage::Off;
        let no_chevron_w = islands(&st, &sh, &mut ctx, None).into_iter().find(|(i, _)| *i == Island::Tray).unwrap().1.w;
        assert!(no_chevron_w < all_rect.w - 16.0);
        st.tray.clear();
        assert!(!islands(&st, &sh, &mut ctx, None).iter().any(|(i, _)| *i == Island::Tray));
        // Switching back to Tray brings the chevron back even with zero tray icons.
        st.cfg.bar.input_language = smooth_core::config::InputLanguage::Tray;
        assert!(islands(&st, &sh, &mut ctx, None).iter().any(|(i, r)| *i == Island::Tray && r.w > 24.0));
    }

    #[test]
    fn neighbours_make_room_for_an_open_panel() {
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (2560.0, 1440.0), (1366.0, 768.0), (1080.0, 1920.0)] {
            for grown in [None, Some((Island::Pill, (456.0, 700.0))), Some((Island::Status, (384.0, 500.0)))] {
                let (mut ctx, st) = screen(w, h);
                let v = islands(&st, &sh, &mut ctx, grown);
                assert!(v.iter().any(|i| i.0 == Island::Pill));
                if let Some((i, s)) = grown {
                    let r = v.iter().find(|x| x.0 == i).unwrap().1;
                    assert_eq!((r.w, r.h), s);
                }
                for (i, r) in &v {
                    assert!(r.x >= 0.0 && r.right() <= w && r.y >= 0.0 && r.bottom() <= h, "{i:?} {r:?} on {w}x{h}");
                }
            }
        }
    }
    #[test]
    fn popovers_clear_the_bar_on_both_edges() {
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (1366.0, 768.0), (800.0, 600.0), (540.0, 960.0)] {
            let (mut ctx, mut st) = screen(w, h);
            for edge in [Edge::Bottom, Edge::Top] {
                st.cfg.bar.edge = edge;
                let row = islands(&st, &sh, &mut ctx, None);
                for (_, from) in &row {
                    for size in [(640.0, 740.0), (800.0, 478.0), (384.0, 500.0)] {
                        let r = popover(&st, ctx, *from, size);
                        assert!(r.x >= MARGIN && r.right() <= w - MARGIN && r.y >= MARGIN && r.bottom() <= h - MARGIN, "{r:?} on {w}x{h}");
                        for (_, island) in &row {
                            match edge {
                                Edge::Bottom => assert!(r.bottom() + 10.0 <= island.y),
                                Edge::Top => assert!(r.y >= island.bottom() + 10.0),
                            }
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn start_and_search_share_an_anchor() {
        let (ctx, mut st) = screen(1920.0, 1080.0);
        st.cfg.bar.magnify = false;
        let button = rect(902.0, 1033.0, 36.0, 32.0);
        for size in [(640.0, 615.0), (800.0, 478.0)] {
            let r = popover(&st, ctx, button, size);
            assert_eq!((r.w, r.h), size);
            assert_eq!(r.cx(), button.cx());
            assert_eq!(r.bottom(), ctx.h - inset(&st) - bar::height(&st) - 10.0);
        }
    }
    #[test]
    fn charge_button_survives_search_unknown_level_and_disconnect() {
        use smooth_core::charge::Charge;
        let sh = shared();
        let (mut ctx, mut st) = screen(1366., 768.);
        st.cfg.bar.order = vec![Island::Pill, Island::Apps, Island::Charge];
        let unknown = Charge::default();
        let known = Charge { percent: Some(73), ..Default::default() };
        for list in [vec![], vec![unknown.clone()], vec![known.clone(), unknown], vec![known.clone(), known], vec![]] {
            let multiple = list.iter().filter(|d| d.percent.is_some()).count() > 1;
            st.charges = list;
            let row = islands(&st, &sh, &mut ctx, None);
            let (kind, r) = *row.last().unwrap();
            assert_eq!(kind, Island::Charge);
            assert!(if multiple { r.w > bar::H } else { r.w == bar::H });
            assert!(r.right() <= ctx.w && r.h == bar::H);
        }
    }
    #[test]
    fn desktop_position_slider_moves_smoothly_to_the_corner() {
        use Island::*;
        let sh = shared();
        for width in [1366., 1920., 2560.] {
            let (mut ctx, mut st) = screen(width, 1080.);
            st.cfg.bar.order = vec![Pill, Apps, Tray, Status, ShowDesktop];
            let mut previous = 0.;
            for value in 50..=100 {
                st.cfg.bar.position_island(ShowDesktop, value);
                st.cfg.repair();
                let row = islands(&st, &sh, &mut ctx, None);
                let (kind, r) = *row.last().unwrap();
                assert_eq!(kind, ShowDesktop);
                assert!(r.x > previous, "{value}% at {width}px");
                assert!(row.windows(2).all(|p| p[0].1.right() + GAP <= p[1].1.x));
                previous = r.x;
            }
            assert_eq!(previous, width - MARGIN - bar::H);
        }
    }

    #[test]
    fn the_button_for_the_desktop_goes_to_the_corner() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1536.4, 864.0);
        st.cfg.bar.order.retain(|i| *i != Island::ShowDesktop);
        let before = islands(&st, &sh, &mut ctx, None);
        st.cfg.bar.order.push(Island::ShowDesktop);
        let mut after = islands(&st, &sh, &mut ctx, None);
        let (i, r) = after.pop().unwrap();
        assert_eq!((i, r.w, r.h), (Island::ShowDesktop, bar::H, bar::H));
        assert!((ctx.w - MARGIN - 1.0..=ctx.w - MARGIN).contains(&r.right()));
        assert_eq!(after, before, "the others do not make room for it");
        // It gives way to a panel that needs its place.
        for (w, stays) in [(300.0, true), (1500.0, false)] {
            let v = islands(&st, &sh, &mut ctx, Some((Island::Pill, (w, 500.0))));
            assert_eq!(v.iter().any(|(i, _)| *i == Island::ShowDesktop), stays);
        }
        // Anywhere else, and without room to stand apart, it is one of the row.
        st.cfg.bar.order.rotate_right(1);
        let v = islands(&st, &sh, &mut ctx, None);
        assert_eq!((v[0].0, v[0].1.right() + GAP), (Island::ShowDesktop, v[1].1.x));
        st.cfg.bar.order.rotate_left(1);
        let w = before.last().unwrap().1.right() - before[0].1.x + 2.0 * MARGIN + GAP + bar::H;
        let v = islands(&st, &sh, &mut screen(w, 864.0).0, None);
        assert_eq!(v[v.len() - 2].1.right() + GAP, v[v.len() - 1].1.x);
    }
    #[test]
    fn a_full_bar_gives_up_widgets_before_apps() {
        let sh = shared();
        let mut st = screen(0.0, 0.0).1;
        // One that may stand apart from the row has a test of its own.
        st.cfg.bar.order = Island::ALL.iter().copied().filter(|i| *i != Island::ShowDesktop).collect();
        for w in [1920.0, 1366.0, 1080.0, 800.0] {
            let mut ctx = screen(w, 900.0).0;
            let v = islands(&st, &sh, &mut ctx, None);
            for must in [Island::Pill, Island::Status, Island::Apps] {
                assert!(v.iter().any(|i| i.0 == must), "{must:?} on {w}");
            }
            let (first, last) = (v[0].1, v[v.len() - 1].1);
            assert!(first.x >= MARGIN && (first.x - (w - last.right())).abs() <= 1.0, "{first:?} {last:?} on {w}");
        }
    }
    #[test]
    fn panels_and_menus_stay_on_the_screen() {
        let (ctx, st) = screen(1366.0, 768.0);
        for x in [0.0, 700.0, 1366.0] {
            let r = above(&st, ctx, rect(x, 720.0, 40.0, 40.0), (400.0, 600.0), 10.0);
            assert!(r.x >= MARGIN && r.right() <= ctx.w - MARGIN && r.y >= MARGIN && r.bottom() < 720.0);
            let r = at(&st, ctx, x, 767.0, (200.0, 300.0));
            assert!(r.x >= MARGIN && r.right() <= ctx.w - MARGIN && r.bottom() <= ctx.h);
        }
    }
    #[test]
    fn custom_bar_height_and_edge_inset_shift_islands_strip_and_popovers() {
        let sh = shared();
        for edge in [Edge::Bottom, Edge::Top] {
            for height in [32.0, 40.0, 64.0] {
                for edge_inset in [0u8, 11, 48] {
                    let (mut ctx, mut st) = screen(1920.0, 1080.0);
                    st.cfg.bar.edge = edge;
                    st.cfg.bar.set_height(height, None);
                    st.cfg.bar.edge_inset = edge_inset;
                    st.cfg.repair();
                    let row = islands(&st, &sh, &mut ctx, None);
                    assert_eq!(strip(&st), f32::from(edge_inset) + height + MARGIN - 1.0);
                    for (kind, r) in &row {
                        assert_eq!(r.h, height, "{kind:?}");
                        if *kind == Island::ShowDesktop {
                            assert_eq!(r.w, height);
                        }
                        match edge {
                            Edge::Bottom => assert_eq!(r.bottom(), ctx.h - f32::from(edge_inset)),
                            Edge::Top => assert_eq!(r.y, f32::from(edge_inset)),
                        }
                        let pop = popover(&st, ctx, *r, (456.0, 520.0));
                        match edge {
                            Edge::Bottom => assert!(pop.bottom() + 10.0 <= r.y, "pop {pop:?} vs island {r:?}"),
                            Edge::Top => assert!(pop.y >= r.bottom() + 10.0, "pop {pop:?} vs island {r:?}"),
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn open_app_buttons_expand_shrink_and_split_cleanly() {
        use smooth_core::tasks::Task;
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        st.tasks =
            vec![Task { id: "pin".into(), windows: vec![], pinned: true }, Task { id: "one".into(), windows: vec![10], pinned: true }, Task { id: "two".into(), windows: vec![20, 21], pinned: false }];
        st.window_order = vec![10, 20, 21];

        st.cfg.bar.app_buttons = AppButtons::Icons;
        let icons_w = islands(&st, &sh, &mut ctx, None).into_iter().find(|(i, _)| *i == Island::Apps).unwrap().1.w;

        st.cfg.bar.app_buttons = AppButtons::Grouped;
        let grouped_w = islands(&st, &sh, &mut ctx, None).into_iter().find(|(i, _)| *i == Island::Apps).unwrap().1.w;
        assert!(grouped_w > icons_w, "grouped open apps should widen ({grouped_w} <= {icons_w})");
        assert!(ctx.app_wide > bar::slot(&st));

        st.cfg.bar.app_buttons = AppButtons::Split;
        let split_w = islands(&st, &sh, &mut ctx, None).into_iter().find(|(i, _)| *i == Island::Apps).unwrap().1.w;
        assert!(split_w > grouped_w, "split multi-window app should widen further ({split_w} <= {grouped_w})");
        assert!(!ctx.app_grouped);

        // Tight screen falls back from Split to Grouped/compact before dropping widgets.
        let mut narrow = Ctx { w: 1050.0, h: 1080.0, ..Default::default() };
        let row = islands(&st, &sh, &mut narrow, None);
        assert!(narrow.app_grouped || narrow.app_wide < bar::wide_bounds(&st).1);
        assert!(row.iter().any(|(i, _)| *i == Island::Apps));
    }
}
