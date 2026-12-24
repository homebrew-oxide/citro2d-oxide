// SPDX-License-Identifier: Zlib

use citro3d::Texture;
use citro3d::tex3ds::SubTexture;

use crate::Color;

/// A part of a texture. Clones refer to the same texture.
#[doc(alias = "C2D_Image")]
#[derive(Clone, Debug, PartialEq)]
pub struct Image {
    pub texture: Texture,
    pub area: SubTexture,
}

impl Image {
    pub(crate) const fn scaled_size(&self, [x, y]: [f32; 2]) -> [f32; 2] {
        [x * self.area.width as f32, y * self.area.height as f32]
    }
}

/// Where and how to draw an image.
#[doc(alias = "C2D_DrawParams")]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DrawParams {
    pub position: [f32; 2],
    /// Width and height in pixels. Negative values flip the image.
    pub size: [f32; 2],
    /// The point of the image that is at the position, and that it turns around.
    pub center: [f32; 2],
    pub depth: f32,
    /// In radians, clockwise.
    pub angle: f32,
}

/// How a tint changes the color of an image. The result is then mixed with the original color,
/// see [`Tint::blend`].
#[doc(alias = "C2D_TintMode")]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TintMode {
    /// Only the tint.
    #[doc(alias = "C2D_TintSolid")]
    #[default]
    Solid,
    /// The image times the tint.
    #[doc(alias = "C2D_TintMult")]
    Multiply,
    /// The image in shades of gray times the tint.
    #[doc(alias = "C2D_TintLuma")]
    Luma,
    /// The image plus the tint.
    #[doc(alias = "C2D_TintAdd")]
    Add,
    /// The image minus the tint.
    #[doc(alias = "C2D_TintSub")]
    Subtract,
    /// The inverted image plus the tint.
    #[doc(alias = "C2D_TintOneMinusAdd")]
    InvertAdd,
    /// The inverted image minus the tint.
    #[doc(alias = "C2D_TintOneMinusSub")]
    InvertSubtract,
}

#[doc(alias = "C2D_Tint")]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tint {
    /// The alpha value applies to the image even if `blend` is 0, except in the modes that add or
    /// subtract, which keep that of the image.
    pub color: Color,
    /// How much of the tinted color to take, from 0 to 1.
    pub blend: f32,
}

impl Default for Tint {
    /// Leaves the image as it is.
    fn default() -> Self {
        Self {
            color: Color::BLACK,
            blend: 0.0,
        }
    }
}

#[doc(alias = "C2D_Corner")]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Corner {
    #[doc(alias = "C2D_TopLeft")]
    TopLeft,
    #[doc(alias = "C2D_TopRight")]
    TopRight,
    #[doc(alias = "C2D_BotLeft")]
    BottomLeft,
    #[doc(alias = "C2D_BotRight")]
    BottomRight,
}

/// The tint at each [`Corner`] of an image. Between them it changes gradually.
#[doc(alias = "C2D_ImageTint")]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ImageTint {
    pub corners: [Tint; 4],
}

impl ImageTint {
    /// The same tint everywhere.
    #[doc(alias = "C2D_PlainImageTint")]
    pub const fn plain(color: Color, blend: f32) -> Self {
        Self {
            corners: [Tint { color, blend }; 4],
        }
    }

    /// Only makes the image transparent, from 0 for invisible to 1.
    #[doc(alias = "C2D_AlphaImageTint")]
    pub const fn alpha(alpha: f32) -> Self {
        Self::plain(Color::from_floats(0.0, 0.0, 0.0, alpha), 0.0)
    }

    #[doc(alias = "C2D_SetImageTint")]
    pub const fn set(&mut self, corner: Corner, color: Color, blend: f32) {
        self.corners[corner as usize] = Tint { color, blend };
    }

    #[doc(alias = "C2D_TopImageTint")]
    pub const fn set_top(&mut self, color: Color, blend: f32) {
        self.set(Corner::TopLeft, color, blend);
        self.set(Corner::TopRight, color, blend);
    }

    #[doc(alias = "C2D_BottomImageTint")]
    pub const fn set_bottom(&mut self, color: Color, blend: f32) {
        self.set(Corner::BottomLeft, color, blend);
        self.set(Corner::BottomRight, color, blend);
    }

    #[doc(alias = "C2D_LeftImageTint")]
    pub const fn set_left(&mut self, color: Color, blend: f32) {
        self.set(Corner::TopLeft, color, blend);
        self.set(Corner::BottomLeft, color, blend);
    }

    #[doc(alias = "C2D_RightImageTint")]
    pub const fn set_right(&mut self, color: Color, blend: f32) {
        self.set(Corner::TopRight, color, blend);
        self.set(Corner::BottomRight, color, blend);
    }
}
