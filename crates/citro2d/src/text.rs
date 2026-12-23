// SPDX-License-Identifier: Zlib

use alloc::vec;
use alloc::vec::Vec;

use citro3d::Result;
use ctru::font::{Edges, GlyphPosition};
use libm::ceilf;

use crate::{Color, Font};

/// Where the lines of a text go.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Align {
    /// Lines start at the position.
    #[doc(alias = "C2D_AlignLeft")]
    #[default]
    Left,
    /// Lines end at the position.
    #[doc(alias = "C2D_AlignRight")]
    Right,
    /// The middle of each line is at the position.
    #[doc(alias = "C2D_AlignCenter")]
    Center,
    /// Lines start at the position and have wider spaces, so that all of them end at the same
    /// place. That is the width for [`TextStyle::wrap`], or the longest line.
    #[doc(alias = "C2D_AlignJustified")]
    Justified,
}

/// How to draw a text.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextStyle {
    /// Black by default.
    #[doc(alias = "C2D_WithColor")]
    pub color: Color,
    pub align: Align,
    /// Whether the position is on the baseline of the first line instead of at its top.
    #[doc(alias = "C2D_AtBaseline")]
    pub at_baseline: bool,
    /// The width in pixels after which lines are broken between words.
    #[doc(alias = "C2D_WordWrap")]
    pub wrap: Option<f32>,
}

impl Default for TextStyle {
    fn default() -> Self {
        Self {
            color: Color::BLACK,
            align: Align::Left,
            at_baseline: false,
            wrap: None,
        }
    }
}

/// Sizes of a font in pixels.
#[derive(Clone, Copy, Debug)]
pub struct Metrics {
    pub cell_height: u8,
    pub baseline: u8,
    pub line_feed: u8,
}

impl Metrics {
    /// The factor that makes all fonts as high as the one of the system.
    fn scale(&self) -> f32 {
        30.0 / f32::from(self.cell_height)
    }
}

/// How to draw glyphs.
#[derive(Clone, Copy, Debug)]
pub struct Placement {
    pub metrics: Metrics,
    pub position: [f32; 2],
    pub scale: [f32; 2],
    pub style: TextStyle,
}

#[derive(Clone, Copy, Debug)]
pub struct Glyph {
    line: u32,
    /// Counts through all lines.
    word: usize,
    pub sheet: usize,
    x: f32,
    width: f32,
    pub texture: Edges,
}

/// Several glyphs without a space between them.
#[derive(Clone, Copy, Debug)]
struct Word {
    start: f32,
    /// Position and width of the last glyph.
    last: [f32; 2],
    /// The line in the text, and the one after long lines were broken.
    original_line: u32,
    line: u32,
    /// How far the word moves when its line is broken.
    offset: f32,
}

/// The glyphs of a text in lines.
#[derive(Clone, Debug, Default)]
pub struct Glyphs {
    glyphs: Vec<Glyph>,
    first_line: u32,
    lines: u32,
    words: usize,
    /// Width of the longest line.
    width: f32,
}

impl Glyphs {
    pub const fn len(&self) -> usize {
        self.glyphs.len()
    }

    pub const fn lines(&self) -> u32 {
        self.lines
    }

    pub const fn words(&self) -> usize {
        self.words
    }

    pub fn new(
        string: &str,
        first_line: u32,
        metrics: &Metrics,
        find: impl FnMut(char) -> GlyphPosition,
    ) -> Self {
        let mut glyphs = Self {
            first_line,
            ..Self::default()
        };
        glyphs.add_lines(string, metrics, find);
        glyphs
    }

    fn add_lines(
        &mut self,
        string: &str,
        metrics: &Metrics,
        mut find: impl FnMut(char) -> GlyphPosition,
    ) {
        for line in string.split('\n') {
            let mut width = 0.0;
            let mut is_in_word = false;
            for character in line.chars() {
                let glyph = find(character);
                if glyph.width > 0.0 {
                    self.glyphs.push(Glyph {
                        line: self.first_line + self.lines,
                        word: self.words,
                        sheet: glyph.sheet,
                        x: width + glyph.x_offset,
                        width: glyph.width,
                        texture: glyph.texture,
                    });
                    is_in_word = true;
                } else if is_in_word {
                    self.words += 1;
                    is_in_word = false;
                }
                width += glyph.x_advance;
            }
            if is_in_word {
                self.words += 1;
            }
            self.lines += 1;
            self.width = self.width.max(width * metrics.scale());
        }
    }

    /// Glyphs with the same texture come one after another.
    pub fn sort(&mut self) {
        self.glyphs.sort_by_key(|glyph| glyph.sheet);
    }

    pub fn size(&self, metrics: &Metrics, [scale_x, scale_y]: [f32; 2]) -> [f32; 2] {
        let line_height = ceilf(scale_y * metrics.scale() * f32::from(metrics.line_feed));
        [scale_x * self.width, line_height * self.lines as f32]
    }

    /// Finds the words. Lines longer than `max_width` are broken before a word.
    fn find_words(&self, scale: f32, max_width: Option<f32>) -> Vec<Word> {
        let unknown = Word {
            start: f32::INFINITY,
            last: [f32::NEG_INFINITY, 0.0],
            original_line: 0,
            line: 0,
            offset: 0.0,
        };
        let mut words = vec![unknown; self.words];
        // After sorting, the first glyph of a word is not always the leftmost one.
        for glyph in &self.glyphs {
            let word = &mut words[glyph.word];
            if glyph.x + glyph.width > word.last[0] + word.last[1] {
                word.last = [glyph.x, glyph.width];
            }
            word.start = word.start.min(glyph.x);
            word.original_line = glyph.line;
            word.line = glyph.line;
        }
        let Some(max_width) = max_width else {
            return words;
        };
        for index in 1..words.len() {
            let previous = words[index - 1];
            let word = &mut words[index];
            if word.original_line != previous.original_line {
                word.line = word.original_line + (previous.line - previous.original_line);
            } else if scale * (previous.offset + word.last[0] + word.last[1]) > max_width {
                word.offset = -word.start;
                word.line = previous.line + 1;
            } else {
                word.offset = previous.offset;
                word.line = previous.line;
            }
        }
        words
    }

    /// The width of each line. `words` is empty if no lines are broken.
    fn line_widths(&self, words: &[Word]) -> Vec<f32> {
        let mut widths = vec![0.0_f32; self.lines as usize];
        for glyph in self.glyphs.iter().filter(|_| words.is_empty()) {
            let width = &mut widths[(glyph.line - self.first_line) as usize];
            *width = width.max(glyph.x + glyph.width);
        }
        for line in words.chunk_by(|a, b| a.line == b.line) {
            let (first, last) = (line[0], line[line.len() - 1]);
            let index = (first.line - self.first_line) as usize;
            widths.resize(widths.len().max(index + 1), 0.0);
            widths[index] = last.last[0] + last.last[1] - first.start;
        }
        widths
    }

    /// Calls `draw` with the position and the size of each glyph.
    pub fn place(
        &self,
        placement: &Placement,
        mut draw: impl FnMut(&Glyph, [f32; 2], [f32; 2]) -> Result,
    ) -> Result {
        let Placement {
            metrics,
            position: [left, mut top],
            scale,
            style,
        } = *placement;
        let [scale_x, scale_y] = scale.map(|scale| scale * metrics.scale());
        let height = scale_y * f32::from(metrics.cell_height);
        let line_height = ceilf(scale_y * f32::from(metrics.line_feed));
        if style.at_baseline {
            top -= scale_y * f32::from(metrics.baseline);
        }

        let is_justified = style.align == Align::Justified;
        let words = if is_justified || style.wrap.is_some() {
            self.find_words(scale_x, style.wrap)
        } else {
            Vec::new()
        };
        let widths = match style.align {
            Align::Right | Align::Center => self.line_widths(&words),
            Align::Left | Align::Justified => Vec::new(),
        };
        let word_starts = if is_justified {
            let width = style.wrap.unwrap_or(scale[0] * self.width);
            justify(&words, left, scale_x, width)
        } else {
            Vec::new()
        };

        for glyph in &self.glyphs {
            let (line, x) = match words.get(glyph.word) {
                Some(word) => (word.line, glyph.x + word.offset),
                None => (glyph.line, glyph.x),
            };
            let index = (line - self.first_line) as usize;
            let x = match style.align {
                Align::Left => left + scale_x * x,
                Align::Right => left + scale_x * (x - widths[index]),
                Align::Center => left + scale_x * (x - widths[index] / 2.0),
                Align::Justified => {
                    let (start, space) = word_starts[glyph.word];
                    start + scale_x * (glyph.x - words[glyph.word].start) + space
                }
            };
            let y = top + line_height * line as f32;
            draw(glyph, [x, y], [scale_x * glyph.width, height])?;
        }
        Ok(())
    }
}

/// Spreads the words of each line over the width. Returns the position of each word without the
/// spaces before it, and the width of these spaces.
fn justify(words: &[Word], left: f32, scale: f32, width: f32) -> Vec<(f32, f32)> {
    let mut starts = Vec::with_capacity(words.len());
    for line in words.chunk_by(|a, b| a.line == b.line) {
        let mut text_width = 0.0;
        let mut end = 0.0;
        for word in line {
            let [last, last_width] = word.last;
            text_width += last + last_width - word.start;
            starts.push((left + scale * end, 0.0));
            end = end + last + last_width - word.start;
        }
        let mut space = width - scale * text_width;
        if line.len() > 1 {
            space /= (line.len() - 1) as f32;
        }
        let first = starts.len() - line.len();
        for (index, (_, spaces)) in starts[first..].iter_mut().enumerate() {
            *spaces = space * index as f32;
        }
    }
    starts
}

/// A text in a font, ready to be drawn.
#[doc(alias(
    "C2D_Text",
    "C2D_TextBuf",
    "C2D_TextBuf_s",
    "C2D_TextBufNew",
    "C2D_TextBufDelete"
))]
#[derive(Clone, Debug)]
pub struct Text {
    font: Font,
    glyphs: Glyphs,
}

impl Text {
    /// Looks up the glyphs of a text, which can have several lines.
    #[doc(alias("C2D_TextParse", "C2D_TextFontParse"))]
    pub fn new(font: &Font, string: &str) -> Self {
        Self {
            font: font.clone(),
            glyphs: Glyphs::new(string, 0, &font.metrics(), |character| font.find(character)),
        }
    }

    /// Looks up the glyphs of the first line of a text. It is drawn below the position by the
    /// height of `line` lines. Returns the rest of the text, which starts with the line break.
    #[doc(alias("C2D_TextParseLine", "C2D_TextFontParseLine"))]
    pub fn from_line<'a>(font: &Font, string: &'a str, line: u32) -> (Self, &'a str) {
        let (first, rest) = string.split_at(string.find('\n').unwrap_or(string.len()));
        let find = |character| font.find(character);
        let glyphs = Glyphs::new(first, line, &font.metrics(), find);
        let font = font.clone();
        (Self { font, glyphs }, rest)
    }

    /// Replaces the text. This uses the same memory again if it is large enough.
    #[doc(alias("C2D_TextBufClear", "C2D_TextBufResize"))]
    pub fn set(&mut self, string: &str) {
        let mut glyphs = core::mem::take(&mut self.glyphs.glyphs);
        glyphs.clear();
        self.glyphs = Glyphs {
            glyphs,
            first_line: self.glyphs.first_line,
            ..Glyphs::default()
        };
        let font = &self.font;
        self.glyphs
            .add_lines(string, &font.metrics(), |character| font.find(character));
    }

    /// Sorts the glyphs, so that fewer draw calls are necessary.
    #[doc(alias = "C2D_TextOptimize")]
    pub fn optimize(&mut self) {
        self.glyphs.sort();
    }

    /// Width and height in pixels, without broken lines.
    #[doc(alias = "C2D_TextGetDimensions")]
    pub fn size(&self, scale: [f32; 2]) -> [f32; 2] {
        self.glyphs.size(&self.font.metrics(), scale)
    }

    /// The number of letters without spaces. Each one is an object for the
    /// [`Renderer`](crate::Renderer).
    #[doc(alias = "C2D_TextBufGetNumGlyphs")]
    pub const fn glyph_count(&self) -> usize {
        self.glyphs.len()
    }

    pub const fn line_count(&self) -> u32 {
        self.glyphs.lines()
    }

    pub const fn word_count(&self) -> usize {
        self.glyphs.words()
    }

    pub const fn font(&self) -> &Font {
        &self.font
    }

    pub(crate) const fn glyphs(&self) -> &Glyphs {
        &self.glyphs
    }
}
