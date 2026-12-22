//! Search the *rendered page*, not a list of old viewports. One small patch
//! per tile keeps the cost bounded even for dense 4K photographs. Positions
//! are signed: a patch can put the new viewport above the current page.
use super::{Row, SAMPLES};
use std::cmp::Reverse;

const LANES: usize = 3;
const BANDS: usize = 24;
const CANDIDATES: usize = 8;

#[derive(Clone, Copy, Default)]
struct Mark {
    x: usize,
    y: usize,
    strength: u16,
}

impl Mark {
    // Isolated black-on-white strokes are extremely common. Include context
    // above and below the edge before capping its frequency, otherwise long
    // documents full of small text would lose every useful landmark.
    fn matches(self, page: &[Row], i: usize, frame: &[Row]) -> bool {
        let Self { x, y, .. } = self;
        if page[i][x].abs_diff(frame[y][x]) > 18 || page[i - 1][x].abs_diff(frame[y - 1][x]) > 18 {
            return false;
        }
        let mut differences = 0;
        for (a, b) in [
            (i, y),
            (i - 1, y - 1),
            (i - 3, y - 3),
            (i + 2, y + 2),
            (i + 5, y + 5),
        ] {
            for col in x - 1..=x + 1 {
                if page[a][col].abs_diff(frame[b][col]) > 24 {
                    differences += 1;
                    if differences > 1 {
                        return false;
                    }
                }
            }
        }
        true
    }
}

#[derive(Clone, Copy, Default)]
pub(super) struct Support {
    pub matches: u8,
    pub unique: u8,
}

impl Support {
    pub fn weight(self) -> u16 {
        u16::from(self.matches) + 2 * u16::from(self.unique)
    }
}

pub(super) struct Landmarks([Mark; BANDS * LANES]);

impl Landmarks {
    pub fn new() -> Self {
        Self([Mark::default(); BANDS * LANES])
    }

    // Called only for edges that moved. In particular, a fixed sidebar or
    // sticky title cannot contribute votes for an old viewport position.
    pub fn observe(&mut self, frame: &[Row], x: usize, y: usize) {
        if x == 0 || x + 1 == SAMPLES || y < 3 || y + 5 >= frame.len() {
            return;
        }
        let tile = (y * BANDS / frame.len()) * LANES + x * LANES / SAMPLES;
        let row = &frame[y];
        let strength = u16::from(row[x].abs_diff(frame[y - 1][x]))
            + u16::from(row[x].abs_diff(row[x - 1]))
            + u16::from(row[x].abs_diff(row[x + 1]))
            + u16::from(frame[y - 3][x].abs_diff(frame[y + 2][x])) / 2;
        if strength > self.0[tile].strength {
            self.0[tile] = Mark { x, y, strength };
        }
    }

    pub fn positions(&self, page: &[Row], frame: &[Row]) -> Vec<(isize, Support)> {
        let h = frame.len();
        let mut votes = vec![Support::default(); page.len() + h];
        let mut occurrences = Vec::new();
        // A common bullet, horizontal rule or grid pattern is not an address.
        let limit = (page.len() / 96).clamp(8, 64);
        for &mark in &self.0 {
            if mark.strength == 0 {
                continue;
            }
            occurrences.clear();
            for i in 3..page.len() - 5 {
                if !mark.matches(page, i, frame) {
                    continue;
                }
                occurrences.push(i);
                if occurrences.len() > limit {
                    break;
                }
            }
            if occurrences.len() <= limit {
                for &i in &occurrences {
                    let support = &mut votes[i + h - mark.y];
                    support.matches += 1;
                    support.unique += u8::from(occurrences.len() == 1);
                }
            }
        }
        let mut ranked: Vec<_> = votes
            .into_iter()
            .enumerate()
            .filter(|&(_, v)| v.matches >= 2)
            .collect();
        if ranked.len() > CANDIDATES {
            ranked.select_nth_unstable_by_key(CANDIDATES, |&(_, n)| Reverse(n.weight()));
            ranked.truncate(CANDIDATES);
        }
        ranked.sort_unstable_by_key(|&(_, n)| Reverse(n.weight()));
        ranked
            .into_iter()
            .map(|(i, n)| (i as isize - h as isize, n))
            .collect()
    }
}
