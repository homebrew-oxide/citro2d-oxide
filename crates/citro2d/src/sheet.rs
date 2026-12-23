// SPDX-License-Identifier: Zlib

use alloc::vec::Vec;

use citro3d::tex3ds::{SubTexture, TextureFile};
use citro3d::{Location, Recorder, Result, Texture};
use ctru::decompress::Source;
use ctru::gpu::TextureWrap;

use crate::Image;

/// A texture with several images on it, from a file of the `tex3ds` tool.
#[doc(alias("C2D_SpriteSheet", "C2D_SpriteSheet_s", "C2D_SpriteSheetFree"))]
#[derive(Clone, Debug)]
pub struct SpriteSheet {
    texture: Texture,
    images: Vec<SubTexture>,
}

impl SpriteSheet {
    /// Loads a sheet from a byte slice, or from a file with
    /// [`Buffered`](ctru::decompress::Buffered).
    #[doc(alias(
        "C2D_SpriteSheetLoad",
        "C2D_SpriteSheetLoadFromMem",
        "C2D_SpriteSheetFromFD",
        "C2D_SpriteSheetLoadFromHandle"
    ))]
    pub fn read(recorder: &mut Recorder, source: impl Source) -> Result<Self> {
        TextureFile::read(recorder, source, Location::Linear).map(Self::from)
    }

    /// The texture that all images share.
    pub const fn texture(&self) -> &Texture {
        &self.texture
    }

    /// The texture that all images share, to change its settings. This has no effect on images
    /// from before.
    pub const fn texture_mut(&mut self) -> &mut Texture {
        &mut self.texture
    }

    #[doc(alias = "C2D_SpriteSheetCount")]
    pub const fn len(&self) -> usize {
        self.images.len()
    }

    pub const fn is_empty(&self) -> bool {
        self.images.is_empty()
    }

    #[doc(alias = "C2D_SpriteSheetGetImage")]
    pub fn image(&self, index: usize) -> Option<Image> {
        Some(Image {
            texture: self.texture.clone(),
            area: *self.images.get(index)?,
        })
    }
}

impl From<TextureFile> for SpriteSheet {
    /// Makes the texture transparent outside of its borders.
    fn from(
        TextureFile {
            mut texture,
            images,
        }: TextureFile,
    ) -> Self {
        texture.set_border(0);
        texture.set_wrap(TextureWrap::ClampToBorder, TextureWrap::ClampToBorder);
        Self { texture, images }
    }
}
