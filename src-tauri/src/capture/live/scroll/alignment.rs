//! Register moving page content, not entire scanlines. An animated widget,
//! cursor or sticky header should not veto matching text next to it.
use super::{
    landmarks::{Landmarks, Support},
    Row, SAMPLES,
};
use std::{cmp::Reverse, ops::Range};

mod overlap;
use overlap::{verify, Fit};

const CONTRAST: u8 = 20;
const MAX_PAIRS_PER_COLUMN: usize = 16_000;
const CANDIDATES: usize = 16;

#[derive(Debug, PartialEq)]
pub(super) enum Alignment {
    Still,
    Unknown,
    Known(usize),
    Extend {
        head: bool,
        added: usize,
        seam: usize,
    },
}

#[derive(Clone, Copy)]
struct Edge {
    y: usize,
    a: u8,
    b: u8,
}

impl Edge {
    fn at(rows: &[Row], x: usize, y: usize) -> Self {
        Self {
            y,
            a: rows[y - 1][x],
            b: rows[y][x],
        }
    }
    fn visible(self) -> bool {
        self.a.abs_diff(self.b) >= CONTRAST
    }
    fn contrast(self) -> i64 {
        i64::from(self.b) - i64::from(self.a)
    }
    fn similar(self, other: Self, tolerance: u8) -> bool {
        (self.a < self.b) == (other.a < other.b)
            && self.a.abs_diff(other.a) <= tolerance
            && self.b.abs_diff(other.b) <= tolerance
    }
    fn agrees(self, other: Self) -> bool {
        // Allow for subpixel text, shadows and compressed frames, but never
        // match the leading edge of a stroke to its trailing edge.
        self.similar(other, 23)
    }
}

#[derive(Clone, Default)]
struct Vote {
    count: usize,
    first: usize,
    last: usize,
    columns: u128,
}

impl Vote {
    fn add(&mut self, x: usize, y: usize) {
        if self.count == 0 || y < self.first {
            self.first = y;
        }
        self.last = self.last.max(y);
        self.columns |= 1 << x;
        self.count += 1;
    }

    fn enough(&self, h: usize) -> bool {
        self.count >= 10
            && self.columns.count_ones() >= 3
            && self.last - self.first >= (h / 28).clamp(8, 32)
    }
}

// An ordinary wheel step should be linear in the viewport, not quadratic in
// the number of glyph edges. Track moving columns separately from animated
// pixels and only do the expensive all-pairs search if patches are inconclusive.
struct Motion {
    marks: Landmarks,
    columns: u128,
    fixed: usize,
    changed: usize,
    body: Range<usize>,
    header: usize,
    footer: usize,
}

impl Motion {
    fn scan(old: &[Row], new: &[Row]) -> Self {
        let mut marks = Landmarks::new();
        let mut changes = [0usize; SAMPLES];
        let (mut fixed, mut changed) = (0, 0);
        for y in 1..new.len() {
            for (x, n) in changes.iter_mut().enumerate() {
                let a = Edge::at(old, x, y);
                let b = Edge::at(new, x, y);
                if !a.visible() && !b.visible() {
                    continue;
                }
                if a.agrees(b) {
                    fixed += 1;
                    continue;
                }
                *n += 1;
                if b.visible() {
                    changed += 1;
                    marks.observe(new, x, y);
                }
            }
        }
        let mut columns = 0u128;
        for (x, n) in changes.into_iter().enumerate() {
            if n >= 2 {
                columns |= 1 << x;
            }
        }
        let body = moving_body(old, new);
        // Shared blank space is not necessarily sticky chrome. A toolbar
        // either has detail of its own or a stable, high-contrast boundary.
        let detail = |rows: &[Row]| {
            rows.windows(2).any(|p| {
                (0..SAMPLES)
                    .any(|x| columns & (1 << x) != 0 && p[0][x].abs_diff(p[1][x]) >= CONTRAST)
            })
        };
        let boundary = |y: usize| {
            y > 0
                && y < old.len()
                && (0..SAMPLES)
                    .filter(|&x| Edge::at(old, x, y).visible() && Edge::at(new, x, y).visible())
                    .count()
                    >= SAMPLES / 3
        };
        let header = if detail(&old[..body.start]) || boundary(body.start) {
            body.start
        } else {
            0
        };
        let footer = if detail(&old[body.end..]) || boundary(body.end) {
            new.len() - body.end
        } else {
            0
        };
        Self {
            marks,
            columns,
            fixed,
            changed,
            body,
            header,
            footer,
        }
    }

    fn localized(&self, height: usize) -> bool {
        self.body.len() * 4 < height * 3 && self.columns.count_ones() < SAMPLES as u32 / 2
    }
}

// Indexed by height + signed displacement. Sample a bounded number of edge
// pairs on photo-heavy pages, then verify the most promising offsets directly.
fn nearby(old: &[Row], new: &[Row], origin: usize, columns: u128) -> Vec<isize> {
    let mut votes = vec![Vote::default(); 2 * old.len()];
    let (mut before, mut after) = (Vec::new(), Vec::new());
    for x in 0..SAMPLES {
        if columns & (1 << x) == 0 {
            continue;
        }
        before.clear();
        after.clear();
        for y in 1..old.len() {
            let a = Edge::at(old, x, y);
            let b = Edge::at(new, x, y);
            // A repeated character might be unchanged at its old location,
            // but it can still be the source of a genuinely displaced edge.
            if a.visible() {
                before.push(a);
            }
            if b.visible() && !b.agrees(a) {
                after.push(b);
            }
        }
        let stride = (before.len() * after.len())
            .div_ceil(MAX_PAIRS_PER_COLUMN)
            .max(1);
        for b in after.iter().skip((x * 37) % stride).step_by(stride) {
            for a in &before {
                if a.similar(*b, 68) {
                    votes[old.len() + a.y - b.y].add(x, b.y);
                }
            }
        }
    }
    let h = old.len();
    let mut candidates: Vec<_> = votes
        .iter()
        .enumerate()
        .filter(|(i, v)| *i != h && v.enough(h - i.abs_diff(h)))
        .collect();
    if candidates.len() > CANDIDATES {
        // Compensate for shorter overlaps without amplifying one lucky row.
        candidates.select_nth_unstable_by_key(CANDIDATES, |(i, v)| {
            let overlap = h - i.abs_diff(h);
            Reverse(v.count * h / overlap.max(h / 3))
        });
        candidates.truncate(CANDIDATES);
    }
    candidates
        .into_iter()
        .map(|(i, _)| (origin + i) as isize - h as isize)
        .collect()
}

// Exclude stable chrome at both ends. Cap the trim so a blank paragraph or
// a partially animated view cannot reduce verification to just the widget.
fn moving_body(old: &[Row], new: &[Row]) -> Range<usize> {
    let h = old.len();
    let changed = |&y: &usize| {
        (0..SAMPLES)
            .filter(|&x| old[y][x].abs_diff(new[y][x]) >= 16)
            .take(3)
            .count()
            == 3
    };
    let trim = h / 4;
    let first = (0..trim).find(changed).unwrap_or(trim);
    let end = (h - trim..h).rfind(changed).map_or(h - trim, |y| y + 1);
    first..end
}

// Cut through a quiet shared strip on the actual end being extended, even
// when the previously accepted frame was at the opposite end of the page.
fn seam(page: &[Row], new: &[Row], fit: &Fit) -> usize {
    let vote = &fit.evidence;
    let cost = |y: usize| {
        let dest = (y as isize + fit.top) as usize;
        (0..SAMPLES)
            .map(|x| {
                let diff = new[y][x].abs_diff(page[dest][x]);
                let ink = new[y][x].abs_diff(new[y - 1][x]);
                u32::from(diff) * 4 + u32::from(ink)
            })
            .sum::<u32>()
    };
    let radius = (new.len() / 24).clamp(3, 64);
    let first = vote
        .first
        .saturating_sub(radius)
        .max(1 + (-fit.top).max(0) as usize);
    let end = new.len().min((page.len() as isize - fit.top) as usize);
    let last = (vote.last + radius).min(end - 1);
    let mut prefix = vec![0u64];
    for y in first..=last {
        prefix.push(prefix[y - first] + u64::from(cost(y)));
    }
    let mut best = (u64::MAX, vote.first);
    for y in vote.first + 3..=vote.last - 3 {
        let a = y.saturating_sub(radius).max(first);
        let b = (y + radius).min(last);
        let local = prefix[y + 4 - first] - prefix[y - 3 - first];
        let around = prefix[b + 1 - first] - prefix[a - first];
        // On equal cost keep as much of the previously captured page as possible.
        let distance = if fit.top < 0 {
            y - vote.first
        } else {
            vote.last - y
        };
        let price =
            (local + 7 * around / (b + 1 - a) as u64) * (vote.last - vote.first + distance) as u64;
        if price < best.0 || (price == best.0 && fit.top > 0) {
            best = (price, y);
        }
    }
    best.1
}

fn choose(mut fits: Vec<Fit>, extent: isize) -> Option<Fit> {
    fits.sort_unstable_by_key(|f| Reverse(f.score));
    let inside = |f: &Fit| (0..=extent).contains(&f.top);
    // A nearly exact full-view return beats a similar strip at an edge. In
    // particular, a long jump back must not turn into a short forward step.
    let known = fits.iter().position(|f| inside(f) && f.agreement >= 90);
    let best = if !inside(fits.first()?) {
        known.unwrap_or(0)
    } else {
        0
    };
    let winner = fits.swap_remove(best);
    for other in fits {
        if winner.top.abs_diff(other.top) <= 1 {
            continue;
        }
        if inside(&winner) && winner.agreement >= 90 && !inside(&other) {
            continue;
        }
        if winner.agreement >= 85
            && winner.support.unique >= 4
            && winner.support.unique > 2 * other.support.unique
            && winner.score > other.score
        {
            continue;
        }
        if other.score * 5 >= winner.score * 4 {
            return None;
        }
    }
    Some(winner)
}

fn locate(
    page: &[Row],
    old: &[Row],
    origin: usize,
    new: &[Row],
    motion: &Motion,
    recovering: bool,
) -> Option<Fit> {
    let extent = page.len() - new.len();
    let local = motion.marks.positions(old, new);
    // A unique patch displacement is only a proposal. Confirm across the
    // overlap with the actual output before accepting the cheap path.
    if let Some(&(dy, votes)) = local.first().filter(|_| !recovering) {
        let runner = local.get(1).map_or(0, |p| p.1.weight());
        if dy != 0
            && dy.unsigned_abs() <= new.len() / 2
            && votes.matches >= 5
            && votes.unique >= 2
            && votes.weight() > 2 * runner
        {
            if let Some(fit) = verify(page, old, new, motion, origin as isize + dy, votes) {
                if fit.agreement >= 75 && fit.evidence.columns.count_ones() >= 5 {
                    return Some(fit);
                }
            }
        }
    }
    // A jump or reversal can land anywhere, even outside the last viewport.
    // Try global patches before dense edge pairing, including both endpoints.
    let mut candidates: Vec<_> = local.iter().map(|&(dy, _)| origin as isize + dy).collect();
    let global = if extent > 0 {
        let positions = motion.marks.positions(page, new);
        candidates.extend(positions.iter().map(|&(y, _)| y));
        candidates.extend([0, extent as isize]);
        positions
    } else {
        local
    };
    let validate = |mut positions: Vec<isize>| -> Vec<Fit> {
        positions.sort_unstable();
        positions.dedup();
        positions
            .into_iter()
            .filter(|&y| y != origin as isize)
            .filter_map(|top| {
                let support = global
                    .iter()
                    .find(|p| p.0 == top)
                    .map(|p| p.1)
                    .unwrap_or_default();
                verify(page, old, new, motion, top, support)
            })
            .collect()
    };
    let mut fits = validate(candidates);
    if !fits
        .iter()
        .any(|fit| fit.agreement >= 75 && fit.evidence.count >= 32 && fit.support.unique >= 2)
    {
        let mut offsets = nearby(old, new, origin, motion.columns);
        if extent > 0 {
            for at in [0, extent] {
                if at != origin {
                    offsets.extend(nearby(&page[at..at + new.len()], new, at, motion.columns));
                }
            }
        }
        offsets.retain(|&y| !fits.iter().any(|f| f.top == y));
        fits.extend(validate(offsets));
    }
    choose(fits, extent as isize)
}

pub(super) fn align(
    page: &[Row],
    old: &[Row],
    origin: usize,
    new: &[Row],
    recovering: bool,
) -> Alignment {
    if old == new {
        return Alignment::Still;
    }
    let extent = page.len() - new.len();
    let motion = Motion::scan(old, new);
    if motion.columns.count_ones() < 3 {
        return Alignment::Still;
    }
    let localized = motion.localized(new.len()) && motion.fixed > motion.changed;
    let Some(best) = locate(page, old, origin, new, &motion, recovering) else {
        return if localized {
            Alignment::Still
        } else {
            Alignment::Unknown
        };
    };
    if localized && best.top.abs_diff(origin as isize) <= 4 && motion.fixed > best.evidence.count {
        return Alignment::Still;
    }
    if (0..=extent as isize).contains(&best.top) {
        return Alignment::Known(best.top as usize);
    }
    Alignment::Extend {
        head: best.top < 0,
        added: best.top.abs_diff(best.top.clamp(0, extent as isize)),
        seam: seam(page, new, &best),
    }
}
