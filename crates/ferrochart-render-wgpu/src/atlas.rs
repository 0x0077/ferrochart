//! Glyph atlases, filled by shelf packers: an
//! R8 texture of coverage bitmaps (text drawn in its color) and an RGBA8
//! texture of color glyphs (emoji from a `GlyphSource`, drawn as is).
//!
//! The coverage atlas starts compact (512²) and grows up to 2048² on demand;
//! the color atlas starts as a 1×1 placeholder and allocates only when a color
//! glyph is actually rasterized.

use std::collections::HashMap;

use ferrochart_text::{GlyphKey, TextEngine};

/// Initial side of the coverage atlas, in texels (256 KB).
const MONO_INIT_SIZE: u32 = 512;
/// Maximum side of the coverage atlas, in texels (4 MB).
const MONO_MAX_SIZE: u32 = 2048;
/// Initial side of the color atlas once a color glyph is used (1 MB).
const COLOR_INIT_SIZE: u32 = 512;
/// Maximum side of the color atlas, in texels (4 MB).
const COLOR_MAX_SIZE: u32 = 1024;

/// Placement of a glyph in an atlas.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Slot {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
    pub left: i32,
    pub top: i32,
    /// In the color atlas.
    pub color: bool,
}

/// One texture with a shelf packer.
pub(crate) struct Shelf {
    label: &'static str,
    format: wgpu::TextureFormat,
    texture: wgpu::Texture,
    pub(crate) view: wgpu::TextureView,
    pub(crate) bind: wgpu::BindGroup,
    size: u32,
    max_size: u32,
    init_size: u32,
    texel_bytes: u32,
    x: u32,
    y: u32,
    row_h: u32,
    pub(crate) version: u64,
}

impl Shelf {
    fn create_texture(
        device: &wgpu::Device,
        label: &str,
        size: u32,
        format: wgpu::TextureFormat,
    ) -> (wgpu::Texture, wgpu::TextureView) {
        let tex_size = size.max(1);
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width: tex_size,
                height: tex_size,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        (texture, view)
    }

    fn create_bind(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        view: &wgpu::TextureView,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ferrochart texture"),
            layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(view),
            }],
        })
    }

    fn new(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        label: &'static str,
        start_size: u32,
        init_size: u32,
        max_size: u32,
        format: wgpu::TextureFormat,
    ) -> Self {
        let (texture, view) = Self::create_texture(device, label, start_size, format);
        let bind = Self::create_bind(device, layout, &view);
        Self {
            label,
            format,
            texture,
            view,
            bind,
            size: start_size,
            max_size,
            init_size,
            texel_bytes: format.block_copy_size(None).unwrap_or(1),
            x: 0,
            y: 0,
            row_h: 0,
            version: 0,
        }
    }

    fn grow(
        &mut self,
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        min_dim: u32,
    ) -> bool {
        let mut next = if self.size == 0 {
            self.init_size
        } else {
            self.size.saturating_mul(2)
        };
        while next < min_dim && next < self.max_size {
            next = next.saturating_mul(2);
        }
        next = next.min(self.max_size);
        if next <= self.size || min_dim > next {
            return false;
        }
        let (texture, view) = Self::create_texture(device, self.label, next, self.format);
        self.bind = Self::create_bind(device, layout, &view);
        self.texture = texture;
        self.view = view;
        self.size = next;
        self.x = 0;
        self.y = 0;
        self.row_h = 0;
        self.version = self.version.wrapping_add(1);
        true
    }

    /// Where a `w × h` bitmap goes; `(origin, invalidated)` where `invalidated`
    /// means earlier slots in this shelf are no longer valid (wrapped or grown).
    fn place(
        &mut self,
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        w: u32,
        h: u32,
    ) -> Option<([u32; 2], bool)> {
        if w == 0 || h == 0 || w > self.max_size || h > self.max_size {
            return None;
        }
        let mut invalidated = false;
        if self.size < w || self.size < h {
            if !self.grow(device, layout, w.max(h)) {
                return None;
            }
            invalidated = true;
        }
        if self.x + w > self.size {
            self.x = 0;
            self.y += self.row_h + 1;
            self.row_h = 0;
        }
        if self.y + h > self.size {
            if self.size < self.max_size && self.grow(device, layout, w.max(h)) {
                invalidated = true;
            } else {
                self.x = 0;
                self.y = 0;
                self.row_h = 0;
                invalidated = true;
            }
        }
        let at = [self.x, self.y];
        self.x += w + 1;
        self.row_h = self.row_h.max(h);
        Some((at, invalidated))
    }

    fn upload(&self, queue: &wgpu::Queue, [x, y]: [u32; 2], w: u32, h: u32, data: &[u8]) {
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.texture,
                mip_level: 0,
                origin: wgpu::Origin3d { x, y, z: 0 },
                aspect: wgpu::TextureAspect::All,
            },
            data,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(w * self.texel_bytes),
                rows_per_image: Some(h),
            },
            wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );
    }
}

pub(crate) struct Atlas {
    pub(crate) mono: Shelf,
    pub(crate) color: Shelf,
    map: HashMap<(GlyphKey, u32), Option<Slot>>,
}

impl Atlas {
    pub(crate) fn new(device: &wgpu::Device, texture_layout: &wgpu::BindGroupLayout) -> Self {
        Self {
            mono: Shelf::new(
                device,
                texture_layout,
                "ferrochart glyph atlas",
                MONO_INIT_SIZE,
                MONO_INIT_SIZE,
                MONO_MAX_SIZE,
                wgpu::TextureFormat::R8Unorm,
            ),
            color: Shelf::new(
                device,
                texture_layout,
                "ferrochart color glyph atlas",
                0,
                COLOR_INIT_SIZE,
                COLOR_MAX_SIZE,
                wgpu::TextureFormat::Rgba8Unorm,
            ),
            map: HashMap::new(),
        }
    }

    /// The slot of the glyph `glyph` (from `TextEngine::glyphs`), rasterizing
    /// and uploading it on first use. `None` for
    /// glyphs without pixels. When an atlas grows or wraps, earlier entries of
    /// that atlas are evicted and its bind group version is bumped.
    pub(crate) fn get(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        texture_layout: &wgpu::BindGroupLayout,
        engine: &TextEngine,
        glyph: GlyphKey,
        size: f32,
    ) -> Option<Slot> {
        let key = (glyph, size.to_bits());
        if let Some(slot) = self.map.get(&key) {
            return *slot;
        }
        let slot = engine.rasterize_key(glyph, size).and_then(|g| {
            let color = g.rgba.is_some();
            let shelf = if color {
                &mut self.color
            } else {
                &mut self.mono
            };
            let data = g.rgba.as_deref().unwrap_or(&g.coverage);
            // A malformed bitmap (from a GlyphSource) is skipped, not
            // uploaded: write_texture panics on a short buffer.
            let texels = (g.width as usize) * (g.height as usize);
            if data.len() != texels * shelf.texel_bytes as usize {
                return None;
            }
            let (at, invalidated) = shelf.place(device, texture_layout, g.width, g.height)?;
            shelf.upload(queue, at, g.width, g.height, data);
            if invalidated {
                self.map.retain(|_, s| s.is_some_and(|s| s.color != color));
            }
            Some(Slot {
                x: at[0],
                y: at[1],
                w: g.width,
                h: g.height,
                left: g.left,
                top: g.top,
                color,
            })
        });
        self.map.insert(key, slot);
        slot
    }
}
