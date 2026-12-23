// SPDX-License-Identifier: Zlib

/// A color with transparency, with red in the lowest byte.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Color(pub u32);

impl Color {
    pub const BLACK: Self = Self::rgb(0, 0, 0);
    pub const WHITE: Self = Self::rgb(0xFF, 0xFF, 0xFF);
    pub const TRANSPARENT: Self = Self(0);

    #[doc(alias = "C2D_Color32")]
    pub const fn rgba(red: u8, green: u8, blue: u8, alpha: u8) -> Self {
        Self(u32::from_le_bytes([red, green, blue, alpha]))
    }

    pub const fn rgb(red: u8, green: u8, blue: u8) -> Self {
        Self::rgba(red, green, blue, 0xFF)
    }

    /// Takes values from 0 to 1.
    #[doc(alias("C2D_Color32f", "C2D_FloatToU8"))]
    pub const fn from_floats(red: f32, green: f32, blue: f32, alpha: f32) -> Self {
        const fn byte(value: f32) -> u8 {
            (255.0 * value.clamp(0.0, 1.0) + 0.5) as u8
        }
        Self::rgba(byte(red), byte(green), byte(blue), byte(alpha))
    }
}

/// The colors at the corners of a shape. A single [`Color`] applies to all of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CornerColors {
    pub top_left: Color,
    pub top_right: Color,
    pub bottom_left: Color,
    pub bottom_right: Color,
}

impl From<Color> for CornerColors {
    fn from(color: Color) -> Self {
        Self {
            top_left: color,
            top_right: color,
            bottom_left: color,
            bottom_right: color,
        }
    }
}
