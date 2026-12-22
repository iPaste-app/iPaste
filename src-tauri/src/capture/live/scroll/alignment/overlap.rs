use super::{Edge, Motion, Row, Support, Vote, SAMPLES};

// Smooth scrolling can change antialiasing even at the correct integer
// displacement. Only admit softer edge matches if the signed gradients across
// the whole column agree. A static / opposite-polarity edge contributes zero
// or negative correlation, regardless of how many blank pixels surround it.
#[derive(Default)]
struct Column {
    total: usize,
    tight: Vote,
    soft: Vote,
    exact: usize,
    dot: i64,
    energy: i64,
}

impl Column {
    fn observe(&mut self, a: Edge, b: Edge, x: usize) {
        self.total += 1;
        let (u, v) = (a.contrast(), b.contrast());
        self.dot += 2 * u * v;
        self.energy += u * u + v * v;
        if !b.visible() || !b.similar(a, 68) {
            return;
        }
        self.soft.add(x, b.y);
        if b.agrees(a) {
            self.tight.add(x, b.y);
            self.exact += usize::from(a.a.abs_diff(b.a) <= 3 && a.b.abs_diff(b.b) <= 3);
        }
    }

    fn votes(&self) -> &Vote {
        if self.soft.count >= 4 && self.dot * 100 >= self.energy * 80 {
            &self.soft
        } else {
            &self.tight
        }
    }
}

pub(super) struct Fit {
    pub(super) top: isize,
    pub(super) score: u64,
    pub(super) agreement: usize,
    pub(super) evidence: Vote,
    pub(super) support: Support,
}

// Both local motion and distant landmarks are hypotheses. Validate each one
// against the actual overlap with the page, including rows well outside the
// previous viewport. Never use a matching icon alone to authorize a write.
pub(super) fn verify(
    page: &[Row],
    old: &[Row],
    new: &[Row],
    motion: &Motion,
    top: isize,
    support: Support,
) -> Option<Fit> {
    let body = &motion.body;
    let first = body.start.max(motion.header + (-top).max(0) as usize) + 1;
    let page_end = (page.len() - motion.footer) as isize;
    let end = body.end.min((page_end - top).max(0) as usize);
    if first >= end {
        return None;
    }
    let step = (end - first).div_ceil(800);
    let mut samples: [Column; SAMPLES] = std::array::from_fn(|_| Column::default());
    for y in (first..end).step_by(step) {
        let dest = (y as isize + top) as usize;
        for (x, col) in samples.iter_mut().enumerate() {
            if motion.columns & (1 << x) == 0 {
                continue;
            }
            let b = Edge::at(new, x, y);
            let a = Edge::at(page, x, dest);
            // Check disappearing strokes, too: a sparse list can be a subset
            // of a denser one without actually being the same content.
            let stationary = Edge::at(old, x, y);
            if (!b.visible() && !a.visible())
                || (b.a.abs_diff(stationary.a) <= 12 && b.b.abs_diff(stationary.b) <= 12)
            {
                continue;
            }
            col.observe(a, b, x);
        }
    }
    let (mut exact, mut total) = (0, 0);
    let mut evidence = Vote::default();
    let (mut score, mut columns, mut strong) = (0u64, 0, 0);
    for col in &samples {
        let hits = col.votes();
        total += col.total;
        if hits.count == 0 {
            continue;
        }
        exact += col.exact;
        if evidence.count == 0 || hits.first < evidence.first {
            evidence.first = hits.first;
        }
        evidence.last = evidence.last.max(hits.last);
        evidence.columns |= hits.columns;
        evidence.count += hits.count;
        let quality = 100 * hits.count / col.total;
        if quality >= 45 && hits.count >= 2 {
            columns += 1;
            if quality >= 75 {
                strong += hits.count;
            }
            score += (hits.count * step).min(24) as u64 * (quality as u64).pow(3);
        }
    }
    // A single short line of text between paragraphs can be enough when
    // independent patches uniquely locate it. Always leave room for a seam.
    let distinctive = support.unique >= 3
        && evidence.count >= 12
        && evidence.columns.count_ones() >= 4
        && evidence.last - evidence.first >= 8;
    if !distinctive && !evidence.enough(end - first) {
        return None;
    }
    let agreement = 100 * evidence.count / total;
    if agreement < 20 && !distinctive {
        return None;
    }
    // If there is substantial animation, require a core of genuinely aligned
    // columns. Numerous weak matches on repeating list rows are not enough.
    if columns < 3
        || (agreement < 60 && strong * 3 < evidence.count)
        || (agreement < 35
            && !distinctive
            && (columns < 6 || strong < 24 || exact * 2 < evidence.count))
    {
        return None;
    }
    score *= (100 + 50 * exact / evidence.count) as u64;
    // In a list, two rows can have nearly identical edges. A patch seen
    // only once in the whole output is more useful than a dozen bullet icons.
    score *= 10 + u64::from(support.unique.min(8));
    Some(Fit {
        top,
        score,
        agreement,
        evidence,
        support,
    })
}
