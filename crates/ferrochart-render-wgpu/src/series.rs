//! GPU-resident series data, organized in chunks.
//!
//! Each (series, LOD level, chunk) owns vertex buffers of `CHUNK_LEN + 1`
//! elements (the extra one is the junction element: the next chunk's first
//! element in this chunk's reference). Chunks are created lazily when a draw
//! first needs them, so only what has been on screen lives on the GPU. A
//! chunk's reference price is frozen at creation; data changes reported by
//! `changes_since` only mark element ranges dirty, which are rewritten before
//! the chunk is drawn next. `DataDelta::Full` (e.g. `set_data`) drops all
//! chunks, which also resets their references.

use std::collections::HashMap;
use std::collections::hash_map::Entry;

use ferrochart_core::chart::ChartDataView;
use ferrochart_core::data::{ANCHOR, DataDelta, IdxSpan, OhlcLevelView, SeriesId};
use ferrochart_core::frame::{PriceMapping, YTransform};
use ferrochart_core::transform_helpers::{
    CHUNK_LEN, chunk_of, chunk_start, initial_chunk_ref, ohlc_rel, v_rel,
};

/// Elements per chunk buffer, including the junction element.
pub(crate) const SLOTS: i64 = CHUNK_LEN + 1;
const OHLC_STRIDE: u64 = 16;
const VALUE_STRIDE: u64 = 4;
/// Bytes of a per-point color buffer (`[r, g, b, a]` per element).
pub(crate) const COLOR_BYTES: u64 = VALUE_STRIDE * SLOTS as u64;

/// Maximum chunks retained on the GPU per series before LRU eviction (~5 MB).
pub(crate) const MAX_CHUNKS_PER_SERIES: usize = 64;

/// The vertex buffers of one chunk.
pub(crate) struct Chunk {
    /// `[open, high, low, close]` relative to `chunk_ref` (linear).
    pub(crate) ohlc: wgpu::Buffer,
    /// The same in `ln` space; created when first drawn in log mode.
    pub(crate) ln: Option<wgpu::Buffer>,
    /// Volumes relative to 0.
    pub(crate) volume: Option<wgpu::Buffer>,
    /// Per-point colors `[r, g, b, a]` (level 0 of value series that have them).
    pub(crate) colors: Option<wgpu::Buffer>,
    /// Frozen reference price.
    pub(crate) reference: f64,
    /// Elements (level space) that must be rewritten before drawing.
    dirty: Option<(i64, i64)>,
    /// Frame sequence number when this chunk was last prepared.
    last_used: u64,
}

/// Per-series GPU state.
#[derive(Default)]
pub(crate) struct SeriesGpu {
    synced: Option<u64>,
    /// Bit `k` set when level `k` has chunks.
    levels: u64,
    chunks: HashMap<(u8, i64), Chunk>,
}

/// Element range of level `level` covering logical span `s`.
fn level_range(level: u8, s: IdxSpan) -> (i64, i64) {
    if level == 0 {
        (s.start, s.end)
    } else {
        let k = u32::from(level);
        ((s.start - ANCHOR) >> k, ((s.end - 1 - ANCHOR) >> k) + 1)
    }
}

fn linear() -> YTransform {
    YTransform {
        a: 0.0,
        b: 0.0,
        view_ref: 0.0,
        mapping: PriceMapping::Linear,
    }
}

fn log() -> YTransform {
    YTransform {
        mapping: PriceMapping::Log,
        ..linear()
    }
}

/// Scratch buffers reused across uploads.
#[derive(Default)]
pub(crate) struct Scratch {
    ohlc: Vec<[f32; 4]>,
    ln: Vec<[f32; 4]>,
    volume: Vec<f32>,
    colors: Vec<[u8; 4]>,
}

/// Level-0 per-point colors of a series: first logical index and values.
pub(crate) type PointColors<'a> = Option<(i64, &'a [u32])>;

impl SeriesGpu {
    /// Pulls the changes since the last sync.
    pub(crate) fn sync(&mut self, data: ChartDataView<'_>, id: SeriesId) {
        let Some(generation) = data.generation(id) else {
            self.chunks.clear();
            self.levels = 0;
            self.synced = None;
            return;
        };
        if self.synced == Some(generation) {
            return;
        }
        let delta = match self.synced {
            None => DataDelta::Full,
            Some(g) => data.changes_since(id, g),
        };
        match delta {
            DataDelta::Full => {
                self.chunks.clear();
                self.levels = 0;
            }
            DataDelta::Range(span) if !span.is_empty() => self.invalidate(span),
            DataDelta::None | DataDelta::Range(_) => {}
        }
        self.synced = Some(generation);
    }

    fn invalidate(&mut self, span: IdxSpan) {
        for level in 0..64_u8 {
            if self.levels & (1 << level) == 0 {
                continue;
            }
            let (lo, hi) = level_range(level, span);
            // `lo - 1`: the previous chunk's junction element may change too.
            for c in chunk_of(level, lo - 1)..=chunk_of(level, hi - 1) {
                let Some(chunk) = self.chunks.get_mut(&(level, c)) else {
                    continue;
                };
                let cs = chunk_start(level, c);
                let (a, b) = (lo.max(cs), hi.min(cs + SLOTS));
                if a < b {
                    chunk.dirty = Some(chunk.dirty.map_or((a, b), |(x, y)| (x.min(a), y.max(b))));
                }
            }
        }
    }

    /// Makes chunk `c` of `view`'s level ready for drawing (creating it, adding
    /// the ln buffer when `need_log`, and rewriting dirty elements). `colors`
    /// (level 0 only) adds a per-point color buffer. `None` if the chunk has no
    /// usable reference price.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        scratch: &mut Scratch,
        view: &OhlcLevelView<'_>,
        colors: PointColors<'_>,
        c: i64,
        need_log: bool,
        frame_seq: u64,
    ) -> Option<&Chunk> {
        let level = view.level;
        let cs = chunk_start(level, c);
        let key = (level, c);
        let chunk = match self.chunks.entry(key) {
            Entry::Occupied(o) => {
                let chunk = o.into_mut();
                chunk.last_used = frame_seq;
                chunk
            }
            Entry::Vacant(slot) => {
                let reference = initial_chunk_ref(view, c)?;
                let make = |label, stride| {
                    device.create_buffer(&wgpu::BufferDescriptor {
                        label: Some(label),
                        size: stride * SLOTS as u64,
                        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                        mapped_at_creation: false,
                    })
                };
                let chunk = Chunk {
                    ohlc: make("ferrochart ohlc chunk", OHLC_STRIDE),
                    ln: None,
                    volume: view
                        .volume
                        .map(|_| make("ferrochart volume chunk", VALUE_STRIDE)),
                    colors: (level == 0 && colors.is_some())
                        .then(|| make("ferrochart color chunk", VALUE_STRIDE)),
                    reference,
                    dirty: Some((cs, cs + SLOTS)),
                    last_used: frame_seq,
                };
                self.levels |= 1 << level;
                slot.insert(chunk)
            }
        };
        if need_log && chunk.ln.is_none() {
            chunk.ln = Some(device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("ferrochart ln chunk"),
                size: OHLC_STRIDE * SLOTS as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
            chunk.dirty = Some((cs, cs + SLOTS));
        }
        if let Some((a, b)) = chunk.dirty.take() {
            write_range(queue, scratch, chunk, view, colors, cs, a, b);
        }
        Some(chunk)
    }

    /// Evicts least-recently-used chunks not drawn in `current_frame` when the
    /// series exceeds [`MAX_CHUNKS_PER_SERIES`], preventing unbounded VRAM
    /// growth when panning across multi-million-bar datasets.
    pub(crate) fn evict_unused(&mut self, current_frame: u64) {
        if self.chunks.len() <= MAX_CHUNKS_PER_SERIES {
            return;
        }
        while self.chunks.len() > MAX_CHUNKS_PER_SERIES {
            let oldest = self
                .chunks
                .iter()
                .filter(|(_, c)| c.last_used != current_frame)
                .min_by_key(|(_, c)| c.last_used)
                .map(|(&k, _)| k);
            let Some(key) = oldest else {
                break;
            };
            self.chunks.remove(&key);
        }
        let mut levels = 0_u64;
        for &(level, _) in self.chunks.keys() {
            levels |= 1 << level;
        }
        self.levels = levels;
    }

    /// Number of chunks on the GPU.
    pub(crate) fn chunk_count(&self) -> usize {
        self.chunks.len()
    }

    /// A prepared chunk.
    pub(crate) fn chunk(&self, level: u8, c: i64) -> Option<&Chunk> {
        self.chunks.get(&(level, c))
    }
}

/// Rewrites elements `a..b` (level space) of a chunk starting at `cs`.
#[allow(clippy::too_many_arguments)]
fn write_range(
    queue: &wgpu::Queue,
    scratch: &mut Scratch,
    chunk: &Chunk,
    view: &OhlcLevelView<'_>,
    colors: PointColors<'_>,
    cs: i64,
    a: i64,
    b: i64,
) {
    use ferrochart_core::data::Column;

    let count = usize::try_from(b - a).unwrap_or(0);
    scratch.ohlc.clear();
    scratch.ohlc.reserve(count);
    let has_ln = chunk.ln.is_some();
    scratch.ln.clear();
    if has_ln {
        scratch.ln.reserve(count);
    }
    let has_vol = chunk.volume.is_some();
    scratch.volume.clear();
    if has_vol {
        scratch.volume.reserve(count);
    }
    let has_colors = chunk.colors.is_some();
    scratch.colors.clear();
    if has_colors {
        scratch.colors.reserve(count);
    }

    let (lin, lg) = (linear(), log());
    let first = view.first;
    let end = view.end();
    let reference = chunk.reference;

    // Hoist the F64/F32 column dispatch out of the 4096-element inner loop.
    match (view.open, view.high, view.low, view.close) {
        (Column::F64(os), Column::F64(hs), Column::F64(ls), Column::F64(cs_col)) => {
            for j in a..b {
                let o = if j >= first && j < end {
                    let p = (j - first) as usize;
                    [os[p], hs[p], ls[p], cs_col[p]]
                } else {
                    [f64::NAN; 4]
                };
                scratch.ohlc.push(ohlc_rel(&lin, o, reference));
                if has_ln {
                    scratch.ln.push(ohlc_rel(&lg, o, reference));
                }
            }
        }
        (Column::F32(os), Column::F32(hs), Column::F32(ls), Column::F32(cs_col)) => {
            for j in a..b {
                let o = if j >= first && j < end {
                    let p = (j - first) as usize;
                    [
                        f64::from(os[p]),
                        f64::from(hs[p]),
                        f64::from(ls[p]),
                        f64::from(cs_col[p]),
                    ]
                } else {
                    [f64::NAN; 4]
                };
                scratch.ohlc.push(ohlc_rel(&lin, o, reference));
                if has_ln {
                    scratch.ln.push(ohlc_rel(&lg, o, reference));
                }
            }
        }
        _ => {
            for j in a..b {
                let o = (|| {
                    Some([
                        view.open.at(first, j)?,
                        view.high.at(first, j)?,
                        view.low.at(first, j)?,
                        view.close.at(first, j)?,
                    ])
                })()
                .unwrap_or([f64::NAN; 4]);
                scratch.ohlc.push(ohlc_rel(&lin, o, reference));
                if has_ln {
                    scratch.ln.push(ohlc_rel(&lg, o, reference));
                }
            }
        }
    }

    if has_colors {
        if let Some((c_first, all)) = colors {
            let c_end = c_first + i64::try_from(all.len()).unwrap_or(i64::MAX);
            for j in a..b {
                let c = if j >= c_first && j < c_end {
                    all[(j - c_first) as usize]
                } else {
                    0
                };
                // 0xRRGGBBAA -> [r, g, b, a]; alpha 0 selects the series color.
                scratch.colors.push(c.to_be_bytes());
            }
        } else {
            scratch.colors.resize(count, [0; 4]);
        }
    }

    if has_vol {
        match view.volume {
            Some(Column::F64(vs)) => {
                for j in a..b {
                    let v = if j >= first && j < end {
                        vs[(j - first) as usize]
                    } else {
                        0.0
                    };
                    scratch.volume.push(v_rel(&lin, v, 0.0));
                }
            }
            Some(Column::F32(vs)) => {
                for j in a..b {
                    let v = if j >= first && j < end {
                        f64::from(vs[(j - first) as usize])
                    } else {
                        0.0
                    };
                    scratch.volume.push(v_rel(&lin, v, 0.0));
                }
            }
            None => scratch.volume.resize(count, 0.0),
        }
    }

    let local = u64::try_from(a - cs).unwrap_or(0);
    queue.write_buffer(
        &chunk.ohlc,
        local * OHLC_STRIDE,
        bytemuck::cast_slice(&scratch.ohlc),
    );
    if let Some(ln) = &chunk.ln {
        queue.write_buffer(ln, local * OHLC_STRIDE, bytemuck::cast_slice(&scratch.ln));
    }
    if let Some(col) = &chunk.colors {
        queue.write_buffer(
            col,
            local * VALUE_STRIDE,
            bytemuck::cast_slice(&scratch.colors),
        );
    }
    if let Some(vol) = &chunk.volume {
        queue.write_buffer(
            vol,
            local * VALUE_STRIDE,
            bytemuck::cast_slice(&scratch.volume),
        );
    }
}

/// Byte offset of element `e` in a chunk starting at `cs`.
pub(crate) fn ohlc_offset(cs: i64, e: i64) -> u64 {
    u64::try_from(e - cs).unwrap_or(0) * OHLC_STRIDE
}

/// Byte offset of element `e` in a chunk's volume buffer.
pub(crate) fn value_offset(cs: i64, e: i64) -> u64 {
    u64::try_from(e - cs).unwrap_or(0) * VALUE_STRIDE
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn level_ranges_cover_buckets() {
        let s = IdxSpan { start: 10, end: 11 };
        assert_eq!(level_range(0, s), (10, 11));
        let (lo, hi) = level_range(2, s);
        assert_eq!(hi - lo, 1);
        assert_eq!(lo, (10 - ANCHOR) >> 2);
    }
}
