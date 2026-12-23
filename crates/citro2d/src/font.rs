// SPDX-License-Identifier: Zlib

use alloc::sync::Arc;
use core::fmt;
use core::ops::Deref;

use citro3d::Texture;
use ctru::decompress::{self, Source, decompress_lz11};
use ctru::font::{self, Edges, GlyphFlags, GlyphPosition};
use ctru::gpu::{TextureFilter, TextureWrap};
use ctru::linear::LinearBuffer;
use ctru::romfs::RomFs;
use ctru::services::apt::AptService;
use ctru::services::cfgu::{Cfg, Region};
use ctru::services::fs::{Fs, MediaType};
use ctru::{Horizon, fs};

use crate::text::Metrics;

/// Why a font cannot be loaded.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum FontError {
    /// Linear memory is full.
    OutOfMemory,
    Font(font::Error),
    /// The GPU cannot use the images of the glyphs.
    Texture(citro3d::Error),
    /// The data ends too early or is damaged.
    Data(decompress::Error),
    File(fs::Error),
}

impl fmt::Display for FontError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OutOfMemory => f.write_str("out of memory"),
            Self::Font(error) => error.fmt(f),
            Self::Texture(error) => error.fmt(f),
            Self::Data(error) => error.fmt(f),
            Self::File(error) => error.fmt(f),
        }
    }
}

impl core::error::Error for FontError {}

impl From<font::Error> for FontError {
    fn from(error: font::Error) -> Self {
        Self::Font(error)
    }
}

impl From<citro3d::Error> for FontError {
    fn from(error: citro3d::Error) -> Self {
        Self::Texture(error)
    }
}

impl From<decompress::Error> for FontError {
    fn from(error: decompress::Error) -> Self {
        Self::Data(error)
    }
}

impl From<fs::Error> for FontError {
    fn from(error: fs::Error) -> Self {
        Self::File(error)
    }
}

/// A font that the GPU can draw. Clones refer to the same memory.
///
/// It gives access to the glyphs through [`ctru::font::Font`].
#[doc(alias("C2D_Font", "C2D_Font_s", "C2D_FontFree"))]
#[derive(Clone, Debug)]
pub struct Font {
    font: Arc<font::Font>,
    sheets: Arc<[Texture]>,
}

impl Deref for Font {
    type Target = font::Font;

    fn deref(&self) -> &font::Font {
        &self.font
    }
}

impl Font {
    pub fn new(font: font::Font) -> Result<Self, FontError> {
        let font = Arc::new(font);
        let sheets = 0..usize::from(font.sheets().sheet_count);
        let sheets = sheets.map(|index| {
            let mut texture = Texture::from_font(&font, index)?;
            texture.set_filter(TextureFilter::Linear, TextureFilter::Linear);
            texture.set_wrap(TextureWrap::ClampToBorder, TextureWrap::ClampToBorder);
            Ok(texture)
        });
        let sheets = sheets.collect::<Result<_, FontError>>()?;
        Ok(Self { font, sheets })
    }

    /// Loads a font (`.bcfnt`) from a byte slice, or from a file with
    /// [`Buffered`](ctru::decompress::Buffered).
    #[doc(alias(
        "C2D_FontLoad",
        "C2D_FontLoadFromMem",
        "C2D_FontLoadFromFD",
        "C2D_FontLoadFromHandle"
    ))]
    pub fn read(mut source: impl Source) -> Result<Self, FontError> {
        const HEADER_SIZE: usize = 0x14;
        const FILE_SIZE: usize = 0x0C;
        let mut header = [0; HEADER_SIZE];
        source.fill(&mut header)?;
        let size = header[FILE_SIZE..].first_chunk().copied();
        let size = size.map_or(0, u32::from_le_bytes) as usize;
        if size < HEADER_SIZE {
            return Err(font::Error::Damaged.into());
        }
        let mut data = LinearBuffer::zeroed(size).ok_or(FontError::OutOfMemory)?;
        let (start, rest) = data.split_at_mut(HEADER_SIZE);
        start.copy_from_slice(&header);
        source.fill(rest)?;
        Self::new(font::Font::new(data)?)
    }

    /// The font of the system.
    pub fn system(apt: &AptService<Horizon>) -> Result<Self, FontError> {
        Self::new(font::Font::shared(apt)?)
    }

    /// The font for the languages of a region. Japan, the USA, Europe and Australia have the
    /// same one. If it is not the font of the system, it is loaded from the files of the system.
    #[doc(alias = "C2D_FontLoadSystem")]
    pub fn for_region(
        region: Region,
        apt: &AptService<Horizon>,
        cfg: &Cfg<Horizon>,
        fs: &Fs<Horizon>,
    ) -> Result<Self, FontError> {
        const TITLE: u64 = 0x0004_009B_0001_4002;
        let font = SystemFont::of(region);
        match cfg.secure_info_get_region() {
            Ok(region) if SystemFont::of(region) != font => {}
            _ => return Self::system(apt),
        }
        let files = RomFs::from_title(fs, TITLE | (font as u64) << 8, MediaType::NAND)?;
        let compressed = files.read(font.path())?;
        let (header, mut compressed) = compressed
            .split_first_chunk()
            .ok_or(decompress::Error::UnexpectedEnd)?;
        let size = u32::from_le_bytes(*header) >> 8;
        let mut data = LinearBuffer::zeroed(size as usize).ok_or(FontError::OutOfMemory)?;
        decompress_lz11(&mut data, &mut compressed)?;
        Self::new(font::Font::new(data)?)
    }

    /// Changes how the glyphs are scaled. This has no effect on texts from before.
    #[doc(alias = "C2D_FontSetFilter")]
    pub fn set_filter(&mut self, magnification: TextureFilter, minification: TextureFilter) {
        for sheet in Arc::make_mut(&mut self.sheets) {
            sheet.set_filter(magnification, minification);
        }
    }

    pub(crate) fn sheets(&self) -> &[Texture] {
        &self.sheets
    }

    pub(crate) fn metrics(&self) -> Metrics {
        let sheets = self.font.sheets();
        Metrics {
            cell_height: sheets.cell_height,
            baseline: sheets.baseline,
            line_feed: self.font.info().line_feed,
        }
    }

    /// The glyph for a character. If the font has none, it is a space with the default width.
    pub(crate) fn find(&self, character: char) -> GlyphPosition {
        let glyph = self.font.glyph_index(character).map(|glyph| {
            self.font
                .glyph_position(glyph, GlyphFlags::empty(), 1.0, 1.0)
        });
        glyph
            .filter(|glyph| glyph.sheet < self.sheets.len())
            .unwrap_or_else(|| GlyphPosition {
                sheet: 0,
                x_offset: 0.0,
                x_advance: self.font.info().default_width.char_width.into(),
                width: 0.0,
                texture: Edges::default(),
                vertices: None,
            })
    }
}

/// The fonts that the system has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SystemFont {
    Standard = 0,
    China = 1,
    Korea = 2,
    Taiwan = 3,
}

impl SystemFont {
    const fn of(region: Region) -> Self {
        match region {
            Region::CHN => Self::China,
            Region::KOR => Self::Korea,
            Region::TWN => Self::Taiwan,
            _ => Self::Standard,
        }
    }

    const fn path(self) -> &'static str {
        match self {
            Self::Standard => "/cbf_std.bcfnt.lz",
            Self::China => "/cbf_zh-Hans-CN.bcfnt.lz",
            Self::Korea => "/cbf_ko-Hang-KR.bcfnt.lz",
            Self::Taiwan => "/cbf_zh-Hant-TW.bcfnt.lz",
        }
    }
}
