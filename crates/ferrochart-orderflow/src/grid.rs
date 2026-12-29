//! The sparse "time column × price level" grid shared by the footprint and
//! the heatmap: columns in CSR form, levels ascending
//! within a column, two values per cell. Only the last column changes; a new
//! time unit opens a new column.

use ferrochart_core::data::Timestamp;
use ferrochart_core::error::{Error, Result};
use ferrochart_core::plugin::MinMaxIndex;

use crate::levels::PriceLevels;

/// How a value is merged into a cell that already has one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Combine {
    /// Add (traded volume).
    Sum,
    /// Keep the larger (resting size of several snapshots).
    Max,
}

/// One column of a [`SparseGrid`]: levels ascending, with their two values.
#[derive(Clone, Copy, Debug)]
pub struct Column<'a> {
    /// Level numbers, ascending.
    pub levels: &'a [i32],
    /// First value of each level (footprint: sell volume; heatmap: size).
    pub a: &'a [f32],
    /// Second value of each level (footprint: buy volume; heatmap: unused).
    pub b: &'a [f32],
}

impl Column<'_> {
    /// Number of levels.
    pub fn len(&self) -> usize {
        self.levels.len()
    }

    /// Whether the column has no levels.
    pub fn is_empty(&self) -> bool {
        self.levels.is_empty()
    }

    /// The values at `level` (0 when absent).
    pub fn at(&self, level: i32) -> (f32, f32) {
        match self.levels.binary_search(&level) {
            Ok(k) => (self.a[k], self.b.get(k).copied().unwrap_or(0.0)),
            Err(_) => (0.0, 0.0),
        }
    }
}

/// Number of consecutive columns merged into one coarse LOD block for zoomed-out
/// heatmap rendering.
pub(crate) const COARSE_BLOCK: usize = 16;

/// Coarse max-merged LOD over completed [`COARSE_BLOCK`]-column runs of a
/// single-channel [`SparseGrid`]. Built incrementally as blocks complete, so
/// updating the active last column never touches it and never allocates.
#[derive(Clone, Debug, Default)]
struct CoarseLod {
    col_start: Vec<u32>,
    level: Vec<i32>,
    a: Vec<f32>,
    /// Reusable merge scratch so building a block allocates only for output growth.
    scratch: Vec<(i32, f32)>,
}

impl CoarseLod {
    fn blocks(&self) -> usize {
        self.col_start.len()
    }

    fn bounds(&self, b: usize) -> (usize, usize) {
        let start = self.col_start[b] as usize;
        let end = self
            .col_start
            .get(b + 1)
            .map_or(self.level.len(), |&s| s as usize);
        (start, end)
    }

    fn column(&self, b: usize) -> Option<Column<'_>> {
        if b >= self.col_start.len() {
            return None;
        }
        let (s, e) = self.bounds(b);
        Some(Column {
            levels: &self.level[s..e],
            a: &self.a[s..e],
            b: &[],
        })
    }

    /// Merges raw columns `first_col .. first_col + COARSE_BLOCK` (taking max
    /// per price level) and appends one coarse block.
    fn push_block(
        &mut self,
        raw_col_start: &[u32],
        raw_level: &[i32],
        raw_a: &[f32],
        first_col: usize,
    ) {
        let Ok(start) = u32::try_from(self.level.len()) else {
            return;
        };
        let end_col = first_col + COARSE_BLOCK;
        let cell_start = raw_col_start[first_col] as usize;
        let cell_end = raw_col_start
            .get(end_col)
            .map_or(raw_level.len(), |&s| s as usize);
        self.scratch.clear();
        self.scratch.reserve(cell_end - cell_start);
        for k in cell_start..cell_end {
            self.scratch.push((raw_level[k], raw_a[k]));
        }
        self.scratch.sort_unstable_by_key(|&(lvl, _)| lvl);
        self.col_start.push(start);
        let mut iter = self.scratch.iter().copied();
        if let Some((mut cur_lvl, mut cur_max)) = iter.next() {
            for (lvl, val) in iter {
                if lvl == cur_lvl {
                    if val > cur_max {
                        cur_max = val;
                    }
                } else {
                    self.level.push(cur_lvl);
                    self.a.push(cur_max);
                    cur_lvl = lvl;
                    cur_max = val;
                }
            }
            self.level.push(cur_lvl);
            self.a.push(cur_max);
        }
    }
}

/// Time columns of price levels with one or two `f32` values each.
#[derive(Clone, Debug)]
pub struct SparseGrid {
    levels: PriceLevels,
    has_b: bool,
    col_times: Vec<Timestamp>,
    /// Offset of each column's first cell in `level`/`a`/`b`.
    col_start: Vec<u32>,
    level: Vec<i32>,
    a: Vec<f32>,
    b: Vec<f32>,
    /// Price extremes of each column (cell edges), for auto scaling.
    extremes: MinMaxIndex,
    /// Last-hit cache in the current (last) column to bypass binary search
    /// when consecutive trades land on the same price level.
    last_hit: Option<(i32, usize)>,
    /// Whether the last column's extremes need syncing into `extremes`.
    extremes_dirty: bool,
    /// Optional 16-column max-merged LOD (populated for single-channel grids).
    coarse: CoarseLod,
}

fn reserve<T>(v: &mut Vec<T>) -> Result<()> {
    v.try_reserve(1).map_err(|_| Error::OutOfMemory)
}

impl SparseGrid {
    pub(crate) fn new(levels: PriceLevels) -> Self {
        Self::with_channels(levels, true)
    }

    /// A single-value grid (`b` stays empty, saving 33% cell memory for
    /// heatmaps that only store one value per cell).
    pub(crate) fn new_single(levels: PriceLevels) -> Self {
        Self::with_channels(levels, false)
    }

    fn with_channels(levels: PriceLevels, has_b: bool) -> Self {
        Self {
            levels,
            has_b,
            col_times: Vec::new(),
            col_start: Vec::new(),
            level: Vec::new(),
            a: Vec::new(),
            b: Vec::new(),
            extremes: MinMaxIndex::new(),
            last_hit: None,
            extremes_dirty: false,
            coarse: CoarseLod::default(),
        }
    }

    /// Number of completed [`COARSE_BLOCK`]-column max-merged blocks.
    pub(crate) fn coarse_blocks(&self) -> usize {
        self.coarse.blocks()
    }

    /// Coarse max-merged block `b` covering raw columns `b*16 .. (b+1)*16`.
    pub(crate) fn coarse_column(&self, b: usize) -> Option<Column<'_>> {
        self.coarse.column(b)
    }

    /// Raw coarse block arrays (`col_start`, `level`, `a`) for GPU upload.
    #[cfg_attr(not(feature = "gpu"), allow(dead_code))]
    pub(crate) fn coarse_raw(&self) -> (&[u32], &[i32], &[f32]) {
        (&self.coarse.col_start, &self.coarse.level, &self.coarse.a)
    }

    /// The price grid.
    pub fn price_levels(&self) -> PriceLevels {
        self.levels
    }

    /// Number of columns.
    pub fn columns(&self) -> usize {
        self.col_times.len()
    }

    /// Number of cells in all columns.
    pub fn cells(&self) -> usize {
        self.level.len()
    }

    /// Column start times, strictly increasing.
    pub fn times(&self) -> &[Timestamp] {
        &self.col_times
    }

    fn bounds(&self, i: usize) -> (usize, usize) {
        let start = self.col_start[i] as usize;
        let end = self
            .col_start
            .get(i + 1)
            .map_or(self.level.len(), |&s| s as usize);
        (start, end)
    }

    /// Column `i`; `None` if out of range.
    pub fn column(&self, i: usize) -> Option<Column<'_>> {
        if i >= self.col_times.len() {
            return None;
        }
        let (s, e) = self.bounds(i);
        Some(Column {
            levels: &self.level[s..e],
            a: &self.a[s..e],
            b: if self.has_b { &self.b[s..e] } else { &[] },
        })
    }

    /// All cells as flat arrays (column `i` is `level[col_start[i]..]` up
    /// to the next column's start), for uploads.
    pub fn raw(&self) -> (&[u32], &[i32], &[f32], &[f32]) {
        (&self.col_start, &self.level, &self.a, &self.b)
    }

    /// Price extremes (cell edges) of columns `from..to`.
    pub fn extremes(&self, from: usize, to: usize) -> Option<(f64, f64)> {
        self.extremes.query(from, to)
    }

    /// Merges `(a, b)` into the cell at `level` of the column starting at
    /// `time`, opening a new column if `time` is after the last one.
    /// Returns whether a column was opened.
    ///
    /// # Errors
    ///
    /// [`Error::TimeNotIncreasing`] if `time` is before the last column;
    /// [`Error::OutOfMemory`].
    pub(crate) fn add(
        &mut self,
        time: Timestamp,
        level: i32,
        a: f32,
        b: f32,
        combine: Combine,
    ) -> Result<bool> {
        let opened = self.add_deferred(time, level, a, b, combine)?;
        self.finish_batch();
        Ok(opened)
    }

    /// Like [`add`](Self::add), but defers updating the last column's
    /// `extremes` segment tree until a new column opens or
    /// [`finish_batch`](Self::finish_batch) is called.
    pub(crate) fn add_deferred(
        &mut self,
        time: Timestamp,
        level: i32,
        a: f32,
        b: f32,
        combine: Combine,
    ) -> Result<bool> {
        let opened = match self.col_times.last() {
            Some(&last) if time < last => {
                return Err(Error::TimeNotIncreasing {
                    index: self.col_times.len(),
                });
            }
            Some(&last) if time == last => false,
            _ => {
                // Flush the previous column's extremes once before opening the next.
                self.finish_batch();
                let prev_cols = self.col_times.len();
                let start = u32::try_from(self.level.len()).map_err(|_| Error::OutOfMemory)?;
                reserve(&mut self.col_times)?;
                reserve(&mut self.col_start)?;
                self.col_times.push(time);
                self.col_start.push(start);
                self.last_hit = None;
                // A single-channel grid (heatmap) seals each completed 16-column
                // block once column `16*k` opens (so the previous 16 columns are
                // immutable and live updates to the last column never allocate).
                if !self.has_b
                    && prev_cols >= COARSE_BLOCK
                    && prev_cols.is_multiple_of(COARSE_BLOCK)
                {
                    let first_col = prev_cols - COARSE_BLOCK;
                    self.coarse
                        .push_block(&self.col_start, &self.level, &self.a, first_col);
                }
                true
            }
        };
        let last = self.col_times.len() - 1;
        let (s, e) = self.bounds(last);
        // Fast path: same level as the immediately preceding trade in this column.
        if !opened
            && let Some((hit_lvl, k)) = self.last_hit
            && hit_lvl == level
        {
            match combine {
                Combine::Sum => {
                    self.a[k] += a;
                    if self.has_b {
                        self.b[k] += b;
                    }
                }
                Combine::Max => {
                    self.a[k] = self.a[k].max(a);
                    if self.has_b {
                        self.b[k] = self.b[k].max(b);
                    }
                }
            }
            return Ok(false);
        }
        // Fast path: strictly above the highest level in this column (or empty column) -> O(1) push.
        if s == e || level > self.level[e - 1] {
            reserve(&mut self.level)?;
            reserve(&mut self.a)?;
            if self.has_b {
                reserve(&mut self.b)?;
            }
            let k = self.level.len();
            self.level.push(level);
            self.a.push(a);
            if self.has_b {
                self.b.push(b);
            }
            self.last_hit = Some((level, k));
            if opened {
                let (lo, hi) = self.levels.edges(level);
                if let Err(err) = self.extremes.push(lo, hi) {
                    self.undo_open(s);
                    return Err(err);
                }
                self.extremes_dirty = false;
            } else {
                self.extremes_dirty = true;
            }
            return Ok(opened);
        }
        match self.level[s..e].binary_search(&level) {
            Ok(off) => {
                let k = s + off;
                match combine {
                    Combine::Sum => {
                        self.a[k] += a;
                        if self.has_b {
                            self.b[k] += b;
                        }
                    }
                    Combine::Max => {
                        self.a[k] = self.a[k].max(a);
                        if self.has_b {
                            self.b[k] = self.b[k].max(b);
                        }
                    }
                }
                self.last_hit = Some((level, k));
            }
            Err(off) => {
                reserve(&mut self.level)?;
                reserve(&mut self.a)?;
                if self.has_b {
                    reserve(&mut self.b)?;
                }
                let k = s + off;
                self.level.insert(k, level);
                self.a.insert(k, a);
                if self.has_b {
                    self.b.insert(k, b);
                }
                self.last_hit = Some((level, k));
                if off == 0 {
                    self.extremes_dirty = true;
                }
            }
        }
        Ok(opened)
    }

    /// Flushes any deferred extremes update for the last column.
    pub(crate) fn finish_batch(&mut self) {
        if !self.extremes_dirty || self.col_times.is_empty() {
            return;
        }
        let last = self.col_times.len() - 1;
        let (s, e) = self.bounds(last);
        if s < e {
            let lo = self.levels.edges(self.level[s]).0;
            let hi = self.levels.edges(self.level[e - 1]).1;
            self.extremes.set_last(lo, hi);
        }
        self.extremes_dirty = false;
    }

    /// Drops a column just opened (after an allocation failure).
    fn undo_open(&mut self, start: usize) {
        self.col_times.pop();
        self.col_start.pop();
        self.level.truncate(start);
        self.a.truncate(start);
        if self.has_b {
            self.b.truncate(start);
        }
        self.last_hit = None;
        self.extremes_dirty = false;
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::float_cmp)]

    use super::*;

    #[test]
    fn columns_stay_sorted_and_sparse() {
        let mut g = SparseGrid::new(PriceLevels::new(0.5, 1).unwrap());
        assert!(g.add(60, 4, 1.0, 0.0, Combine::Sum).unwrap());
        assert!(!g.add(60, 2, 0.0, 2.0, Combine::Sum).unwrap());
        assert!(!g.add(60, 4, 1.0, 3.0, Combine::Sum).unwrap());
        assert!(g.add(120, 3, 5.0, 0.0, Combine::Max).unwrap());
        assert!(!g.add(120, 3, 4.0, 1.0, Combine::Max).unwrap());
        assert_eq!(g.columns(), 2);
        let c = g.column(0).unwrap();
        assert_eq!(c.levels, &[2, 4]);
        assert_eq!((c.a, c.b), (&[0.0, 2.0][..], &[2.0, 3.0][..]));
        assert_eq!(c.at(3), (0.0, 0.0));
        assert_eq!(g.column(1).unwrap().at(3), (5.0, 1.0));
        assert_eq!(g.extremes(0, 1), Some((0.75, 2.25)));
        assert_eq!(g.extremes(1, 2), Some((1.25, 1.75)));
        assert!(matches!(
            g.add(60, 1, 1.0, 1.0, Combine::Sum),
            Err(Error::TimeNotIncreasing { .. })
        ));
        assert!(g.column(2).is_none());
        let (start, level, _, _) = g.raw();
        assert_eq!((start, level), (&[0, 2][..], &[2, 4, 3][..]));
    }
}
