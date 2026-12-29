//! Where the islands go: side by side, the whole row in the middle of the screen.

use crate::{rect, Rect};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Item<K> {
    pub kind: K,
    pub w: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed<K> {
    pub kind: K,
    pub x: f32,
    pub w: f32,
}

/// A row of islands, centred as a whole.
pub fn row<K: Copy>(items: &[Item<K>], width: f32, gap: f32) -> Vec<Placed<K>> {
    let total = items.iter().map(|i| i.w + gap).sum::<f32>() - gap;
    let mut x = ((width - total) / 2.0).round();
    let mut out = Vec::with_capacity(items.len());
    for i in items {
        out.push(Placed { kind: i.kind, x, w: i.w });
        x += i.w + gap;
    }
    out
}

/// One island of a row takes a different width and the others make room for it. `hold` says which
/// point of it stays where it was: 0 is the left edge, 1 the right one. Who no longer fits is left out.
pub fn grow<K: Copy + PartialEq>(row: &[Placed<K>], who: K, w: f32, hold: f32, width: f32, gap: f32, margin: f32) -> Vec<Placed<K>> {
    let Some(at) = row.iter().position(|p| p.kind == who) else { return row.to_vec() };
    let (old, last) = (row[at], (width - margin - w).max(margin));
    let new = Placed { x: (old.x + (old.w - w) * hold).round().clamp(margin, last), w, ..old };
    let mut out = vec![new];
    let mut x = new.x;
    for p in row[..at].iter().rev() {
        x = (x - gap - p.w).min(p.x);
        if x < margin {
            break;
        }
        out.insert(0, Placed { x, ..*p });
    }
    let mut x = new.x + new.w + gap;
    for p in &row[at + 1..] {
        x = x.max(p.x);
        if x + p.w > width - margin {
            break;
        }
        out.push(Placed { x, ..*p });
        x += p.w + gap;
    }
    out
}

/// How many apps fit. With overflow one slot goes to the "more" button.
pub fn fit_apps(count: usize, slot: f32, pad: f32, room: f32) -> usize {
    let slots = ((room - pad) / slot).floor().max(1.0) as usize;
    if count <= slots {
        count
    } else {
        slots.saturating_sub(1)
    }
}

/// Resolved layout for the Apps island on one screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AppsFit {
    /// How many entries fit directly on the bar.
    pub count: usize,
    /// Width of each expanded (open) entry; equals `slot` when collapsed to icons only.
    pub wide: f32,
    /// Whether overflow leaves room for the "more apps" button.
    pub overflow: bool,
}

/// Fits a sequence of app entries where `open[i]` marks an open entry that wants to expand.
/// Expands open entries up to `wide_max`, smoothly compresses down to `wide_min` when tight,
/// then collapses to compact `slot` icons before overflowing into the "more" button.
pub fn fit_app_buttons(open: &[bool], slot: f32, wide_max: f32, wide_min: f32, pad: f32, room: f32) -> AppsFit {
    let n = open.len();
    let open_n = open.iter().filter(|&&o| o).count();
    let closed_n = n - open_n;
    let avail = (room - pad).max(0.0);
    if open_n == 0 || wide_max <= slot {
        let count = fit_apps(n, slot, pad, room);
        return AppsFit { count, wide: slot, overflow: count < n };
    }
    let closed_w = closed_n as f32 * slot;
    if closed_w + open_n as f32 * wide_max <= avail {
        return AppsFit { count: n, wide: wide_max, overflow: false };
    }
    let shrunk = ((avail - closed_w) / open_n as f32).floor();
    if shrunk >= wide_min.max(slot) {
        return AppsFit { count: n, wide: shrunk.min(wide_max), overflow: false };
    }
    if (n as f32) * slot <= avail {
        return AppsFit { count: n, wide: slot, overflow: false };
    }
    let count = fit_apps(n, slot, pad, room);
    AppsFit { count, wide: slot, overflow: count < n }
}

/// Partition of available system tray icons between the bar island and the overflow flyout.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrayPartition {
    pub bar: Vec<usize>,
    pub overflow: Vec<usize>,
    pub chevron: bool,
}

/// Splits `available` tray icons `(pin_key, tray_index)` into bar vs overflow flyout,
/// guaranteeing every available icon appears in exactly one list.
pub fn partition_tray(available: &[(&str, usize)], pins: &[String], show_all: bool, max_bar: usize) -> TrayPartition {
    let mut used = vec![false; available.len()];
    let mut pinned = Vec::new();
    for key in pins {
        for (pos, &(pin_key, idx)) in available.iter().enumerate() {
            if !used[pos] && pin_key == key {
                used[pos] = true;
                pinned.push(idx);
            }
        }
    }
    let mut unpinned = Vec::new();
    for (pos, &(_, idx)) in available.iter().enumerate() {
        if !used[pos] {
            unpinned.push(idx);
        }
    }
    let (mut bar, mut overflow) = if show_all {
        pinned.extend(unpinned);
        (pinned, Vec::new())
    } else {
        (pinned, unpinned)
    };
    let chevron = !overflow.is_empty() || bar.len() > max_bar;
    if chevron {
        let cap = max_bar.saturating_sub(1);
        if bar.len() > cap {
            let mut spilled = bar.split_off(cap);
            spilled.extend(overflow);
            overflow = spilled;
        }
    }
    TrayPartition { bar, overflow, chevron }
}

/// Where a dragged thing belongs, given the centres of all things in order (its own included).
/// A neighbour gives way only once the pointer passes its centre.
pub fn drop_index(centres: &[f32], from: usize, x: f32) -> usize {
    let mut i = from;
    while i + 1 < centres.len() && x > centres[i + 1] {
        i += 1;
    }
    while i > 0 && x < centres[i - 1] {
        i -= 1;
    }
    i
}

pub fn move_item<T>(v: &mut Vec<T>, from: usize, to: usize) {
    if from != to && from < v.len() && to < v.len() {
        let x = v.remove(from);
        v.insert(to, x);
    }
}

/// Where a window of that size goes when it is dropped at a point: around it, but never over the
/// edges of `work`, and no larger than that.
pub fn land(size: (f32, f32), at: (f32, f32), work: Rect) -> Rect {
    let (w, h) = (size.0.min(work.w), size.1.min(work.h));
    let within = |v: f32, a: f32, b: f32| v.clamp(a, b.max(a)).round();
    rect(within(at.0 - w / 2.0, work.x, work.right() - w), within(at.1 - h / 2.0, work.y, work.bottom() - h), w, h)
}

/// Tight bounding box `(x, y, w, h)` covering `boxes`, clamped to `0..w` and `0..h`.
/// Empty input yields `(0, 0, 1, 1)` so an input window stays tiny and never spans the screen.
pub fn input_bounds(boxes: &[(i32, i32, i32, i32, i32)], w: i32, h: i32) -> (i32, i32, i32, i32) {
    let (mw, mh) = (w.max(0), h.max(0));
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
    for &(l, t, r, b, _) in boxes {
        let (l, t, r, b) = (l.clamp(0, mw), t.clamp(0, mh), r.clamp(0, mw), b.clamp(0, mh));
        if r > l && b > t {
            min_x = min_x.min(l);
            min_y = min_y.min(t);
            max_x = max_x.max(r);
            max_y = max_y.max(b);
        }
    }
    if min_x < max_x && min_y < max_y {
        (min_x, min_y, max_x - min_x, max_y - min_y)
    } else {
        (0, 0, 1, 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_dropped_window_stays_on_its_screen() {
        let work = rect(-1920.0, 360.0, 1920.0, 1040.0);
        assert_eq!(land((800.0, 600.0), (-960.0, 880.0), work), rect(-1360.0, 580.0, 800.0, 600.0));
        assert_eq!(land((800.0, 600.0), (-1919.0, 361.0), work), rect(-1920.0, 360.0, 800.0, 600.0));
        assert_eq!(land((800.0, 600.0), (-1.0, 1399.0), work), rect(-800.0, 800.0, 800.0, 600.0));
        assert_eq!(land((2560.0, 1400.0), (-5.0, 900.0), work), work);
    }
    fn it(k: char, w: f32) -> Item<char> {
        Item { kind: k, w }
    }
    fn even(p: &[Placed<char>]) -> bool {
        p.windows(2).all(|w| (w[1].x - w[0].x - w[0].w - 8.0).abs() < 1e-3)
    }
    #[test]
    fn the_row_is_centred_whatever_is_in_it() {
        for items in [vec![it('p', 230.0)], vec![it('s', 232.0), it('p', 230.0), it('a', 346.0), it('i', 96.0)], vec![it('p', 200.0), it('a', 300.0)]] {
            let p = row(&items, 1920.0, 8.0);
            let last = p.last().unwrap();
            assert!(even(&p) && p.len() == items.len(), "{p:?}");
            assert!((p[0].x - (1920.0 - last.x - last.w)).abs() <= 1.0, "{p:?}");
        }
    }
    #[test]
    fn neighbours_step_back_from_the_one_that_grows() {
        let r = row(&[it('s', 200.0), it('p', 200.0), it('a', 300.0)], 1200.0, 8.0);
        let p = grow(&r, 'p', 400.0, 0.5, 1200.0, 8.0, 8.0);
        assert!(even(&p) && p.len() == 3);
        assert_eq!(p[1].x + 200.0, r[1].x + 100.0, "it stays over the same place");
        // The one at the end grows outwards and nobody has to move.
        let p = grow(&r, 's', 300.0, 1.0, 1200.0, 8.0, 8.0);
        assert_eq!((p[0].x + p[0].w, p[1], p[2]), (r[0].x + r[0].w, r[1], r[2]));
    }
    #[test]
    fn what_grows_stays_on_the_screen() {
        let r = row(&[it('w', 100.0), it('s', 200.0), it('p', 200.0), it('a', 300.0)], 1000.0, 8.0);
        let p = grow(&r, 's', 400.0, 1.0, 1000.0, 8.0, 8.0);
        assert_eq!(p[0], Placed { kind: 's', x: 8.0, w: 400.0 });
        assert!(even(&p) && p.last().unwrap().x + p.last().unwrap().w <= 992.0);
        assert_eq!(p.iter().map(|p| p.kind).collect::<String>(), "spa", "the outermost gives way");
    }
    #[test]
    fn overflow_keeps_room_for_more() {
        assert_eq!(fit_apps(5, 40.0, 10.0, 210.0), 5);
        assert_eq!(fit_apps(6, 40.0, 10.0, 210.0), 4);
        assert_eq!(fit_apps(3, 40.0, 10.0, 0.0), 0);
    }
    #[test]
    fn expanded_app_buttons_shrink_before_collapsing_and_overflowing() {
        let open = [false, true, true];
        assert_eq!(fit_app_buttons(&open, 42.0, 70.0, 54.0, 52.0, 300.0), AppsFit { count: 3, wide: 70.0, overflow: false });
        assert_eq!(fit_app_buttons(&open, 42.0, 70.0, 54.0, 52.0, 216.0), AppsFit { count: 3, wide: 61.0, overflow: false });
        assert_eq!(fit_app_buttons(&open, 42.0, 70.0, 54.0, 52.0, 185.0), AppsFit { count: 3, wide: 42.0, overflow: false });
        assert_eq!(fit_app_buttons(&open, 42.0, 70.0, 54.0, 52.0, 150.0), AppsFit { count: 1, wide: 42.0, overflow: true });
        // Icons-only mode (wide_max <= slot) behaves identically to fit_apps.
        assert_eq!(fit_app_buttons(&open, 42.0, 42.0, 42.0, 52.0, 300.0), AppsFit { count: 3, wide: 42.0, overflow: false });
    }
    #[test]
    fn neighbours_wait_for_the_pointer() {
        let c = [20.0, 60.0, 100.0, 140.0];
        assert_eq!(drop_index(&c, 1, 95.0), 1);
        assert_eq!(drop_index(&c, 1, 101.0), 2);
        assert_eq!(drop_index(&c, 1, 500.0), 3);
        assert_eq!(drop_index(&c, 3, 19.0), 0);
        let mut v = vec![1, 2, 3, 4];
        move_item(&mut v, 0, 2);
        assert_eq!(v, [2, 3, 1, 4]);
    }
    #[test]
    fn input_bounds_tightly_wraps_active_regions() {
        assert_eq!(input_bounds(&[], 1920, 1080), (0, 0, 1, 1));
        assert_eq!(input_bounds(&[(500, 500, 500, 520, 0), (-50, -50, -10, -10, 0)], 1920, 1080), (0, 0, 1, 1));
        let bar_and_panel = [(400, 1020, 1520, 1080, 20), (760, 420, 1160, 1020, 24)];
        let b = input_bounds(&bar_and_panel, 1920, 1080);
        assert_eq!(b, (400, 420, 1120, 660));
        assert!(b.2 < 1920 && b.3 < 1080);
        assert_eq!(input_bounds(&[(-40, 1030, 2000, 1120, 18)], 1920, 1080), (0, 1030, 1920, 50));
    }
    #[test]
    fn tray_partition_splits_bar_and_overflow_cleanly() {
        let s = |k: &str| k.to_string();
        let avail = [("a", 0), ("b", 1), ("c", 2), ("d", 3)];
        assert_eq!(partition_tray(&[], &[], false, 6), TrayPartition { bar: vec![], overflow: vec![], chevron: false });
        // Default Windows 11 mode: nothing pinned -> chevron only, all in overflow.
        assert_eq!(partition_tray(&avail, &[], false, 6), TrayPartition { bar: vec![], overflow: vec![0, 1, 2, 3], chevron: true });
        // Mixed pinned + unpinned respects pin order.
        assert_eq!(partition_tray(&avail, &[s("c"), s("a")], false, 6), TrayPartition { bar: vec![2, 0], overflow: vec![1, 3], chevron: true });
        // All pinned -> no chevron needed.
        assert_eq!(partition_tray(&avail, &[s("d"), s("b"), s("a"), s("c")], false, 6), TrayPartition { bar: vec![3, 1, 0, 2], overflow: vec![], chevron: false });
        // Tight bar budget spills excess pins to the front of overflow while keeping room for chevron.
        assert_eq!(partition_tray(&avail, &[s("c"), s("a"), s("d")], false, 2), TrayPartition { bar: vec![2], overflow: vec![0, 3, 1], chevron: true });
        // Show-all fits without chevron when within budget, or spills cleanly when capped.
        assert_eq!(partition_tray(&avail, &[s("c")], true, 4), TrayPartition { bar: vec![2, 0, 1, 3], overflow: vec![], chevron: false });
        assert_eq!(partition_tray(&avail, &[s("c")], true, 3), TrayPartition { bar: vec![2, 0], overflow: vec![1, 3], chevron: true });
        // Duplicate pin keys never duplicate or lose icons.
        let dup = [("x", 0), ("x", 1), ("y", 2)];
        assert_eq!(partition_tray(&dup, &[s("x")], false, 6), TrayPartition { bar: vec![0, 1], overflow: vec![2], chevron: true });
    }
}
