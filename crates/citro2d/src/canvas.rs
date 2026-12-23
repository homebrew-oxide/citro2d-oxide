// SPDX-License-Identifier: Zlib

use core::ops::{Deref, DerefMut};

use citro3d::{
    Channels, Clear, Error, Recorder, RenderTarget, Result, TexEnv, Texture, VertexBuffers,
};
use ctru::gpu::gx::ListFlags;
use ctru::gpu::{
    ColorOperand, CombinerFunction, CombinerSource, CullMode, Primitive, ProcTexLut, ShaderType,
    TestFunction, WriteMask,
};
use libm::{cosf, sinf, sqrtf};

use crate::mode::Mode;
use crate::renderer::{Dirty, Vertex};
use crate::text::{Glyphs, Placement};
use crate::{
    Color, CornerColors, DrawParams, Image, ImageTint, Renderer, Sprite, Text, TextStyle, shader,
};

/// Draws in the current frame. It gives access to the settings of the [`Renderer`] too.
///
/// Objects are collected as long as they have the same texture and settings. The rest of them
/// is sent when the canvas is dropped. Use [`Self::finish`] to see the errors of that.
///
/// All functions that draw fail with [`Error::Full`] and draw nothing if the renderer has no
/// room left in this frame.
#[derive(Debug)]
pub struct Canvas<'a> {
    renderer: &'a mut Renderer,
    recorder: &'a mut Recorder,
}

impl Deref for Canvas<'_> {
    type Target = Renderer;

    fn deref(&self) -> &Renderer {
        self.renderer
    }
}

impl DerefMut for Canvas<'_> {
    fn deref_mut(&mut self) -> &mut Renderer {
        self.renderer
    }
}

impl Drop for Canvas<'_> {
    fn drop(&mut self) {
        let _ = self.flush();
    }
}

type Point = [f32; 2];

/// The corners of a rectangle in the order of [`Corner`](crate::Corner).
fn corners([x, y]: Point, [width, height]: [f32; 2]) -> [Point; 4] {
    [
        [x, y],
        [x + width, y],
        [x, y + height],
        [x + width, y + height],
    ]
}

/// The corners of an image that may be turned.
fn image_corners(params: &DrawParams) -> [Point; 4] {
    let [x, y] = params.position;
    let start = params.center.map(|value| -value);
    let mut points = corners(start, params.size.map(f32::abs));
    if params.angle != 0.0 {
        let (sin, cos) = (sinf(params.angle), cosf(params.angle));
        points = points.map(|[x, y]| [x * cos - y * sin, y * cos + x * sin]);
    }
    points.map(|point| [point[0] + x, point[1] + y])
}

impl<'a> Canvas<'a> {
    pub(crate) const fn new(renderer: &'a mut Renderer, recorder: &'a mut Recorder) -> Self {
        Self { renderer, recorder }
    }

    /// Sets up the GPU for 2D graphics: shaders, vertices, combiner stages, depth test and
    /// culling.
    #[doc(alias = "C2D_Prepare")]
    pub fn prepare(&mut self) -> Result {
        let Self { renderer, recorder } = self;
        renderer.dirty = Dirty::ALL;
        renderer.mode = Mode::Solid;
        renderer.table = None;
        renderer.texture = None;

        recorder.bind_program(&renderer.program)?;
        *recorder.attributes() = renderer.attributes.clone();
        let mut buffers = VertexBuffers::new();
        buffers.add(&renderer.vertices, 4, 0x3210)?;
        recorder.set_buffers(buffers);

        // The modes use the first four stages. The last one mixes in the color of the fade.
        *recorder.stage(4) = TexEnv::new();
        let mut fade = TexEnv::new();
        fade.sources(
            Channels::RGB,
            [
                CombinerSource::Previous,
                CombinerSource::Constant,
                CombinerSource::Constant,
            ],
        );
        fade.color_operands([
            ColorOperand::SourceColor,
            ColorOperand::SourceColor,
            ColorOperand::OneMinusSourceAlpha,
        ]);
        fade.function(Channels::RGB, CombinerFunction::Interpolate);
        fade.color(renderer.fade.0);
        *recorder.stage(5) = fade;

        // Objects with the same depth cover each other in the order of the calls.
        let effect = recorder.effect();
        effect.depth_test(true, TestFunction::GreaterOrEqual, WriteMask::ALL);
        effect.cull(CullMode::None);
        Ok(())
    }

    /// Sends all objects so far to the command list.
    #[doc(alias = "C2D_Flush")]
    pub fn flush(&mut self) -> Result {
        let Renderer { indices, drawn, .. } = &mut *self.renderer;
        let range = *drawn..indices.len();
        if range.is_empty() {
            return Ok(());
        }
        *drawn = range.end;
        self.recorder
            .draw_elements(Primitive::Triangles, indices, range)
    }

    /// Sends the rest of the objects.
    pub fn finish(mut self) -> Result {
        self.flush()
    }

    /// Gives access to the GPU after a [`flush`](Self::flush), for example for 3D graphics.
    /// Call [`Self::prepare`] before you go on with the canvas if you change its settings.
    pub fn recorder(&mut self) -> Result<&mut Recorder> {
        self.flush()?;
        Ok(self.recorder)
    }

    /// Fills a render target with a color.
    #[doc(alias = "C2D_TargetClear")]
    pub fn clear(&mut self, target: &RenderTarget, color: Color) -> Result {
        self.flush()?;
        self.recorder.split(ListFlags::empty());
        self.recorder
            .clear(target, Clear::ALL, color.0.swap_bytes(), 0);
        Ok(())
    }

    /// Draws into a render target from now on.
    #[doc(alias = "C2D_SceneBegin")]
    pub fn draw_on(&mut self, target: &RenderTarget) -> Result {
        self.flush()?;
        self.recorder.draw_on(target);
        self.set_scene_target(target);
        Ok(())
    }

    /// Sets the size of the scene to that of a render target.
    #[doc(alias = "C2D_SceneTarget")]
    pub fn set_scene_target(&mut self, target: &RenderTarget) {
        let is_shown = self.recorder.is_shown(target);
        self.renderer
            .set_scene_size(target.width().into(), target.height().into(), is_shown);
    }

    fn set_mode(&mut self, mode: Mode) {
        if self.renderer.mode != mode {
            self.renderer.mode = mode;
            self.renderer.dirty.mode = true;
        }
    }

    fn set_texture(&mut self, texture: &Texture) {
        if self.renderer.texture.as_ref() != Some(texture) {
            self.renderer.texture = Some(texture.clone());
            self.renderer.dirty.texture = true;
        }
    }

    /// Applies changed settings. Objects from before are drawn without them.
    fn update(&mut self) -> Result {
        let dirty = self.renderer.dirty;
        if dirty == Dirty::NONE {
            return Ok(());
        }
        self.flush()?;

        let Self { renderer, recorder } = self;
        let uniforms = recorder.uniforms(ShaderType::Vertex);
        if dirty.projection {
            uniforms.set_matrix(shader::PROJECTION, &renderer.projection, 4);
        }
        if dirty.view {
            uniforms.set_matrix(shader::VIEW, &renderer.view, 4);
        }
        if dirty.texture {
            match &renderer.texture {
                Some(texture) => recorder.bind_texture(0, texture)?,
                None => recorder.unbind_texture(0),
            }
        }
        if dirty.fade {
            recorder.stage(5).color(renderer.fade.0);
        }
        if dirty.mode {
            for (index, stage) in renderer.mode.stages().into_iter().enumerate() {
                *recorder.stage(index) = stage;
            }
            if let Some(table) = renderer.mode.table()
                && renderer.table != Some(table)
            {
                renderer.table = Some(table);
                let (proctex, values) = renderer.table(table);
                recorder.bind_proctex(Some((1, proctex.clone())));
                recorder.bind_proctex_table(ProcTexLut::AlphaMap, Some(values.clone()));
            }
        }
        renderer.dirty = Dirty::NONE;
        Ok(())
    }

    const fn check_space(&self, vertices: usize, indices: usize) -> Result {
        let renderer = &*self.renderer;
        if renderer.vertices.len() - renderer.vertex_count < vertices
            || renderer.indices.capacity() - renderer.indices.len() < indices
        {
            return Err(Error::Full);
        }
        Ok(())
    }

    /// Adds vertices, and indices that count from the first of them.
    fn push(&mut self, vertices: &[Vertex], indices: &[u16]) -> Result {
        let idle = self.recorder.idle();
        let renderer = &mut *self.renderer;
        let first = renderer.vertex_count;
        let end = first + vertices.len();
        renderer
            .vertices
            .get_mut(idle)
            .get_mut(first..end)
            .ok_or(Error::Full)?
            .copy_from_slice(vertices);
        for index in indices {
            renderer
                .indices
                .extend_from_slice(idle, &[first as u16 + index])?;
        }
        renderer.vertex_count = end;
        Ok(())
    }

    /// Adds a rectangle, with its corners in the order of [`Corner`](crate::Corner).
    fn push_quad(&mut self, vertices: &[Vertex; 4]) -> Result {
        self.push(vertices, &[0, 2, 1, 1, 2, 3])
    }

    #[doc(alias = "C2D_DrawImage")]
    pub fn draw_image(
        &mut self,
        image: &Image,
        params: &DrawParams,
        tint: Option<&ImageTint>,
    ) -> Result {
        self.check_space(4, 6)?;
        self.set_mode(Mode::Image(self.renderer.tint_mode));
        self.set_texture(&image.texture);
        self.update()?;

        let area = &image.area;
        let mut texture = [
            area.top_left(),
            area.top_right(),
            area.bottom_left(),
            area.bottom_right(),
        ];
        let [width, height] = params.size;
        if width < 0.0 {
            texture.swap(0, 1);
            texture.swap(2, 3);
        }
        if height < 0.0 {
            texture.swap(0, 2);
            texture.swap(1, 3);
        }

        let points = image_corners(params);
        let tints = tint.copied().unwrap_or_default().corners;
        self.push_quad(&core::array::from_fn(|corner| {
            let [x, y] = points[corner];
            Vertex {
                position: [x, y, params.depth],
                texture: texture[corner],
                shape: [0.0, tints[corner].blend],
                color: tints[corner].color.0,
            }
        }))
    }

    /// Draws an image with its top left corner at a position. The scale is 1 for the size of
    /// the image, and negative values flip it.
    #[doc(alias = "C2D_DrawImageAt")]
    pub fn draw_image_at(
        &mut self,
        image: &Image,
        position: [f32; 2],
        depth: f32,
        tint: Option<&ImageTint>,
        scale: [f32; 2],
    ) -> Result {
        let params = DrawParams {
            position,
            size: image.scaled_size(scale),
            center: [0.0; 2],
            depth,
            angle: 0.0,
        };
        self.draw_image(image, &params, tint)
    }

    /// Draws an image with its center at a position, turned clockwise by an angle in radians.
    ///
    /// A negative scale flips the image, but it also puts the opposite corner of the image at
    /// the place of the top left one. Use [`Sprite::set_scale`] to keep the center.
    #[doc(alias = "C2D_DrawImageAtRotated")]
    pub fn draw_image_rotated(
        &mut self,
        image: &Image,
        position: [f32; 2],
        depth: f32,
        angle: f32,
        tint: Option<&ImageTint>,
        scale: [f32; 2],
    ) -> Result {
        let size = image.scaled_size(scale);
        let params = DrawParams {
            position,
            size,
            center: [size[0] / 2.0, size[1] / 2.0],
            depth,
            angle,
        };
        self.draw_image(image, &params, tint)
    }

    #[doc(alias("C2D_DrawSprite", "C2D_DrawSpriteTinted"))]
    pub fn draw_sprite(&mut self, sprite: &Sprite, tint: Option<&ImageTint>) -> Result {
        self.draw_image(&sprite.image, &sprite.params, tint)
    }

    #[doc(alias = "C2D_DrawTriangle")]
    pub fn draw_triangle(&mut self, points: [([f32; 2], Color); 3], depth: f32) -> Result {
        self.check_space(3, 3)?;
        self.set_mode(Mode::Solid);
        self.update()?;
        let vertices = points.map(|([x, y], color)| Vertex {
            position: [x, y, depth],
            color: color.0,
            ..Vertex::default()
        });
        self.push(&vertices, &[0, 1, 2])
    }

    /// Draws a line between two points that can have different colors.
    #[doc(alias = "C2D_DrawLine")]
    pub fn draw_line(
        &mut self,
        start: ([f32; 2], Color),
        end: ([f32; 2], Color),
        thickness: f32,
        depth: f32,
    ) -> Result {
        let ([x0, y0], start_color) = start;
        let ([x1, y1], end_color) = end;
        let (dx, dy) = (x1 - x0, y1 - y0);
        let length = sqrtf(dx * dx + dy * dy);
        let half = thickness / 2.0;
        let (ux, uy) = ((-dy / length) * half, (dx / length) * half);
        self.draw_quad(
            Mode::Solid,
            [
                [x0 - ux, y0 - uy],
                [x1 - ux, y1 - uy],
                [x0 + ux, y0 + uy],
                [x1 + ux, y1 + uy],
            ],
            depth,
            CornerColors {
                top_left: start_color,
                top_right: end_color,
                bottom_left: start_color,
                bottom_right: end_color,
            },
        )
    }

    /// Draws a rectangle from its top left corner on.
    #[doc(alias("C2D_DrawRectangle", "C2D_DrawRectSolid"))]
    pub fn draw_rectangle(
        &mut self,
        position: [f32; 2],
        size: [f32; 2],
        depth: f32,
        colors: impl Into<CornerColors>,
    ) -> Result {
        self.draw_quad(Mode::Solid, corners(position, size), depth, colors.into())
    }

    /// Draws the ellipse that fits into a rectangle. The colors are those at the corners of the
    /// rectangle.
    ///
    /// A change between ellipses and other objects takes time, so draw them one after another.
    #[doc(alias("C2D_DrawEllipse", "C2D_DrawEllipseSolid"))]
    pub fn draw_ellipse(
        &mut self,
        position: [f32; 2],
        size: [f32; 2],
        depth: f32,
        colors: impl Into<CornerColors>,
    ) -> Result {
        self.draw_quad(Mode::Circle, corners(position, size), depth, colors.into())
    }

    /// Draws a circle around a point, see [`Self::draw_ellipse`].
    #[doc(alias("C2D_DrawCircle", "C2D_DrawCircleSolid"))]
    pub fn draw_circle(
        &mut self,
        center: [f32; 2],
        radius: f32,
        depth: f32,
        colors: impl Into<CornerColors>,
    ) -> Result {
        let position = center.map(|value| value - radius);
        self.draw_ellipse(position, [radius * 2.0; 2], depth, colors)
    }

    fn draw_quad(
        &mut self,
        mode: Mode,
        points: [Point; 4],
        depth: f32,
        colors: CornerColors,
    ) -> Result {
        const CIRCLE: [Point; 4] = [[-1.0, -1.0], [1.0, -1.0], [-1.0, 1.0], [1.0, 1.0]];
        self.check_space(4, 6)?;
        self.set_mode(mode);
        self.update()?;
        let shape = match mode {
            Mode::Circle => CIRCLE,
            _ => [[0.0; 2]; 4],
        };
        let colors = [
            colors.top_left,
            colors.top_right,
            colors.bottom_left,
            colors.bottom_right,
        ];
        self.push_quad(&core::array::from_fn(|corner| {
            let [x, y] = points[corner];
            Vertex {
                position: [x, y, depth],
                texture: [0.0; 2],
                shape: shape[corner],
                color: colors[corner].0,
            }
        }))
    }

    /// Draws a text with its top left corner at a position, or as the style says. The scale is
    /// 1 for the normal size, in which letters of the system font are 30 pixels high.
    #[doc(alias = "C2D_DrawText")]
    pub fn draw_text(
        &mut self,
        text: &Text,
        position: [f32; 2],
        depth: f32,
        scale: [f32; 2],
        style: &TextStyle,
    ) -> Result {
        let placement = Placement {
            metrics: text.font().metrics(),
            position,
            scale,
            style: *style,
        };
        self.draw_glyphs(text.font().sheets(), text.glyphs(), &placement, depth)
    }

    pub(crate) fn draw_glyphs(
        &mut self,
        sheets: &[Texture],
        glyphs: &Glyphs,
        placement: &Placement,
        depth: f32,
    ) -> Result {
        if glyphs.len() == 0 {
            return Ok(());
        }
        self.check_space(glyphs.len() * 4, glyphs.len() * 6)?;
        self.set_mode(Mode::Text);
        glyphs.place(placement, |glyph, position, size| {
            self.set_texture(&sheets[glyph.sheet]);
            self.update()?;
            let edges = &glyph.texture;
            let texture = [
                [edges.left, edges.top],
                [edges.right, edges.top],
                [edges.left, edges.bottom],
                [edges.right, edges.bottom],
            ];
            let points = corners(position, size);
            self.push_quad(&core::array::from_fn(|corner| {
                let [x, y] = points[corner];
                Vertex {
                    position: [x, y, depth],
                    texture: texture[corner],
                    shape: [0.0, 1.0],
                    color: placement.style.color.0,
                }
            }))
        })
    }
}
