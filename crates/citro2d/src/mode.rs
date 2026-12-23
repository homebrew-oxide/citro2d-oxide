// SPDX-License-Identifier: Zlib

use citro3d::{Channels, TexEnv};
use ctru::gpu::{ColorOperand, CombinerFunction, CombinerSource};

use crate::TintMode;

/// How the color of a pixel is computed. A change needs a new draw call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Solid,
    Circle,
    Text,
    Image(TintMode),
}

/// What the procedural texture does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Table {
    /// Passes the strength of a tint through in the alpha channel.
    Blend,
    /// Is opaque in a circle around the origin with a radius of 1.
    Circle,
}

/// Mixes the image with `tinted`, by the strength in the procedural texture.
const fn mix(stage: &mut TexEnv, channels: Channels, tinted: CombinerSource) {
    use CombinerSource::{Texture0, Texture3};
    stage.sources(channels, [Texture0, tinted, Texture3]);
    stage.color_operands([
        ColorOperand::SourceColor,
        ColorOperand::SourceColor,
        ColorOperand::OneMinusSourceAlpha,
    ]);
    stage.function(Channels::RGB, CombinerFunction::Interpolate);
}

/// Takes the alpha value of the vertex times that of another source.
const fn modulate_alpha(stage: &mut TexEnv, first: CombinerSource, second: CombinerSource) {
    stage.sources(
        Channels::ALPHA,
        [first, second, CombinerSource::PrimaryColor],
    );
    stage.function(Channels::ALPHA, CombinerFunction::Modulate);
}

impl Mode {
    /// The first four combiner stages.
    pub const fn stages(self) -> [TexEnv; 4] {
        use CombinerFunction as Function;
        use CombinerSource::{Constant, Previous, PrimaryColor, Texture0, Texture3};

        let mut stages = [TexEnv::new(); 4];
        let [first, second, third, fourth] = &mut stages;
        match self {
            Self::Solid => {
                first.sources(Channels::BOTH, [PrimaryColor; 3]);
                first.function(Channels::BOTH, Function::Replace);
            }
            Self::Circle | Self::Text => {
                let shape = match self {
                    Self::Circle => Texture3,
                    _ => Texture0,
                };
                first.sources(Channels::RGB, [PrimaryColor; 3]);
                first.function(Channels::RGB, Function::Replace);
                modulate_alpha(first, PrimaryColor, shape);
            }
            Self::Image(TintMode::Solid) => {
                mix(first, Channels::RGB, PrimaryColor);
                modulate_alpha(first, Texture0, PrimaryColor);
            }
            Self::Image(TintMode::Multiply) => {
                first.sources(Channels::BOTH, [Texture0, PrimaryColor, PrimaryColor]);
                first.function(Channels::BOTH, Function::Modulate);
                mix(second, Channels::RGB, Previous);
            }
            Self::Image(TintMode::Luma) => {
                // The dot product takes signed values with an offset of a half.
                first.sources(Channels::RGB, [Texture0, Constant, Constant]);
                first.function(Channels::RGB, Function::MultiplyAdd);
                modulate_alpha(first, Texture0, PrimaryColor);
                first.color(0x0080_8080);
                // The brightness of red, green and blue is 0.299, 0.587 and 0.114. These are
                // halved with an offset of a half, and the dot product multiplies by four.
                second.sources(Channels::RGB, [Previous, Constant, PrimaryColor]);
                second.function(Channels::RGB, Function::Dot3Rgb);
                second.color(0x008E_CAA6);
                third.sources(Channels::RGB, [Previous, PrimaryColor, PrimaryColor]);
                third.function(Channels::RGB, Function::Modulate);
                mix(fourth, Channels::RGB, Previous);
            }
            Self::Image(
                tint @ (TintMode::Add
                | TintMode::Subtract
                | TintMode::InvertAdd
                | TintMode::InvertSubtract),
            ) => {
                first.sources(Channels::RGB, [Texture0, PrimaryColor, PrimaryColor]);
                if matches!(tint, TintMode::InvertAdd | TintMode::InvertSubtract) {
                    first.color_operands([
                        ColorOperand::OneMinusSourceColor,
                        ColorOperand::SourceColor,
                        ColorOperand::OneMinusSourceAlpha,
                    ]);
                }
                first.function(
                    Channels::RGB,
                    match tint {
                        TintMode::Add | TintMode::InvertAdd => Function::Add,
                        _ => Function::Subtract,
                    },
                );
                mix(second, Channels::BOTH, Previous);
            }
        }
        stages
    }

    pub const fn table(self) -> Option<Table> {
        match self {
            Self::Solid | Self::Text => None,
            Self::Circle => Some(Table::Circle),
            Self::Image(_) => Some(Table::Blend),
        }
    }
}
