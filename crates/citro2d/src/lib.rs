// SPDX-License-Identifier: Zlib
//! 2D graphics for the GPU of the 3DS.
//!
//! A [`Renderer`] collects shapes, images and text, and draws them with as few draw calls as
//! possible. [`Renderer::begin`] gives a [`Canvas`] for the current frame of
//! [`citro3d`]:
//!
//! ```no_run
//! # fn draw(
//! #     context: &mut citro3d::Context,
//! #     renderer: &mut citro2d::Renderer,
//! #     target: &citro3d::RenderTarget,
//! # ) -> citro3d::Result {
//! use citro2d::Color;
//! use citro3d::FrameFlags;
//! use ctru::gpu::gx::ListFlags;
//!
//! let Some(mut frame) = context.begin_frame(FrameFlags::SYNC_DRAW) else {
//!     return Ok(());
//! };
//! let mut canvas = renderer.begin(&mut frame)?;
//! canvas.clear(target, Color::BLACK)?;
//! canvas.draw_on(target)?;
//! canvas.draw_rectangle([20.0, 20.0], [100.0, 50.0], 0.0, Color::WHITE)?;
//! canvas.finish()?;
//! frame.finish(ListFlags::empty())
//! # }
//! ```
//!
//! Positions are in pixels from the top left corner. Something with a greater depth covers
//! what has a lower one, and for the same depth the order of the calls counts.
//!
//! This crate has no unsafe code. [`citro3d`] keeps all memory of a frame until the GPU is done
//! with it, so images, sheets and fonts can be dropped at any time.
#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;
#[cfg(test)]
extern crate std;

mod canvas;
mod color;
mod font;
mod image;
mod mode;
mod renderer;
mod shader;
mod sheet;
mod sprite;
#[cfg(test)]
mod tests;
mod text;

pub use canvas::Canvas;
pub use color::{Color, CornerColors};
pub use font::{Font, FontError};
pub use image::{Corner, DrawParams, Image, ImageTint, Tint, TintMode};
pub use renderer::{DEFAULT_MAX_OBJECTS, Renderer, create_screen_target};
pub use sheet::SpriteSheet;
pub use sprite::Sprite;
pub use text::{Align, Text, TextStyle};
