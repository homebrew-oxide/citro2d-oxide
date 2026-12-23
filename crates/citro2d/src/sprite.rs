// SPDX-License-Identifier: Zlib

use citro3d::math::degrees;

use crate::{DrawParams, Image};

/// An image together with its place on the screen.
#[doc(alias = "C2D_Sprite")]
#[derive(Clone, Debug, PartialEq)]
pub struct Sprite {
    pub image: Image,
    pub params: DrawParams,
}

impl Sprite {
    /// Places an image in its own size at the origin. For an image on a
    /// [`SpriteSheet`](crate::SpriteSheet), see [`SpriteSheet::image`](crate::SpriteSheet::image).
    #[doc(alias("C2D_SpriteFromImage", "C2D_SpriteFromSheet"))]
    pub fn new(image: Image) -> Self {
        let params = DrawParams {
            size: image.scaled_size([1.0, 1.0]),
            ..DrawParams::default()
        };
        Self { image, params }
    }

    /// Multiplies the size. Negative values flip the image.
    #[doc(alias = "C2D_SpriteScale")]
    pub const fn scale(&mut self, x: f32, y: f32) {
        self.params.size[0] *= x;
        self.params.size[1] *= y;
        self.params.center[0] *= x;
        self.params.center[1] *= y;
    }

    /// Turns the image clockwise by an angle in radians.
    #[doc(alias = "C2D_SpriteRotate")]
    pub const fn rotate(&mut self, radians: f32) {
        self.params.angle += radians;
    }

    #[doc(alias = "C2D_SpriteRotateDegrees")]
    pub const fn rotate_degrees(&mut self, angle: f32) {
        self.rotate(degrees(angle));
    }

    #[doc(alias = "C2D_SpriteMove")]
    pub const fn translate(&mut self, x: f32, y: f32) {
        self.params.position[0] += x;
        self.params.position[1] += y;
    }

    /// Sets the size relative to that of the image. Negative values flip the image. The center
    /// stays at the same place of the image.
    #[doc(alias = "C2D_SpriteSetScale")]
    pub const fn set_scale(&mut self, x: f32, y: f32) {
        let DrawParams { size, center, .. } = &mut self.params;
        let relative = [center[0] / size[0], center[1] / size[1]];
        *size = self.image.scaled_size([x, y]);
        *center = [(relative[0] * size[0]).abs(), (relative[1] * size[1]).abs()];
    }

    #[doc(alias = "C2D_SpriteSetRotation")]
    pub const fn set_rotation(&mut self, radians: f32) {
        self.params.angle = radians;
    }

    #[doc(alias = "C2D_SpriteSetRotationDegrees")]
    pub const fn set_rotation_degrees(&mut self, angle: f32) {
        self.set_rotation(degrees(angle));
    }

    /// Sets the center relative to the size, from 0 to 1.
    #[doc(alias = "C2D_SpriteSetCenter")]
    pub const fn set_center(&mut self, x: f32, y: f32) {
        let [width, height] = self.params.size;
        self.params.center = [x * width, y * height];
    }

    /// Sets the center in pixels.
    #[doc(alias = "C2D_SpriteSetCenterRaw")]
    pub const fn set_center_raw(&mut self, x: f32, y: f32) {
        self.params.center = [x, y];
    }

    #[doc(alias = "C2D_SpriteSetPos")]
    pub const fn set_position(&mut self, x: f32, y: f32) {
        self.params.position = [x, y];
    }

    #[doc(alias = "C2D_SpriteSetDepth")]
    pub const fn set_depth(&mut self, depth: f32) {
        self.params.depth = depth;
    }
}
