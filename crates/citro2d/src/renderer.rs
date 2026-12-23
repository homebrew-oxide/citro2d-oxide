// SPDX-License-Identifier: Zlib

use alloc::sync::Arc;

use bytemuck::{Pod, Zeroable};
use citro3d::math::{Handedness, Mat4, Side, degrees};
use citro3d::{
    Attributes, Buffer, Error, IndexBuffer, Output, ProcTex, ProcTexTable, Recorder, RenderTarget,
    Result, State, Texture,
};
use ctru::gpu::gx::{TransferFlags, TransferFormat};
use ctru::gpu::{
    AttributeFormat, ColorFormat, DepthFormat, ProcTexClamp, ProcTexFilter, ProcTexMap, Program,
};

use crate::mode::{Mode, Table};
use crate::{Canvas, Color, TintMode, shader};

/// A good start for [`Renderer::new`].
#[doc(alias = "C2D_DEFAULT_MAX_OBJECTS")]
pub const DEFAULT_MAX_OBJECTS: usize = 4096;

#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
#[repr(C)]
pub struct Vertex {
    pub position: [f32; 3],
    pub texture: [f32; 2],
    /// Coordinates on the procedural texture.
    pub shape: [f32; 2],
    pub color: u32,
}

/// What the GPU has to be told before the next object is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Dirty {
    pub projection: bool,
    pub view: bool,
    pub texture: bool,
    pub mode: bool,
    pub fade: bool,
}

impl Dirty {
    pub const NONE: Self = Self {
        projection: false,
        view: false,
        texture: false,
        mode: false,
        fade: false,
    };
    pub const ALL: Self = Self {
        projection: true,
        view: true,
        texture: true,
        mode: true,
        fade: true,
    };
}

/// Collects 2D objects for the GPU. The settings here last from frame to frame.
///
/// Drawing happens on a [`Canvas`], which also gives access to these settings.
#[derive(Debug)]
pub struct Renderer {
    pub(crate) program: Arc<Program>,
    pub(crate) attributes: Attributes,
    pub(crate) vertices: Buffer<Vertex>,
    pub(crate) vertex_count: usize,
    pub(crate) indices: IndexBuffer<u16>,
    /// The number of indices that are part of a draw call already.
    pub(crate) drawn: usize,
    frame: Option<u32>,
    blend: (ProcTex, Arc<ProcTexTable>),
    circle: (ProcTex, Arc<ProcTexTable>),
    /// What is bound at the moment.
    pub(crate) table: Option<Table>,
    pub(crate) mode: Mode,
    pub(crate) texture: Option<Texture>,
    pub(crate) dirty: Dirty,
    pub(crate) projection: Mat4,
    pub(crate) view: Mat4,
    pub(crate) fade: Color,
    pub(crate) tint_mode: TintMode,
}

impl Renderer {
    /// Allocates memory for a number of objects per frame. Each shape, image or letter is one.
    /// The limit is 16384.
    #[doc(alias("C2D_Init", "C2D_Fini"))]
    pub fn new(max_objects: usize) -> Result<Self> {
        const VERTICES_PER_OBJECT: usize = 4;
        const INDICES_PER_OBJECT: usize = 6;
        const MAX_VERTICES: usize = 1 << u16::BITS;
        if max_objects > MAX_VERTICES / VERTICES_PER_OBJECT {
            return Err(Error::InvalidSize);
        }

        let mut program = Program::new();
        program.set_vertex_shader(shader::vertex_shader())?;
        let mut attributes = Attributes::new();
        attributes.add_loader(None, AttributeFormat::Float, 3);
        attributes.add_loader(None, AttributeFormat::Float, 2);
        attributes.add_loader(None, AttributeFormat::Float, 2);
        attributes.add_loader(None, AttributeFormat::UnsignedByte, 4);

        let mut blend = ProcTex::new(0, 1);
        blend.clamp(ProcTexClamp::ClampToEdge, ProcTexClamp::ClampToEdge);
        blend.combiner(ProcTexMap::U, Some(ProcTexMap::V));
        blend.filter(ProcTexFilter::Linear);
        let ramp = ProcTexTable::new(&core::array::from_fn(|index| index as f32 / 128.0));

        let mut circle = ProcTex::new(0, 1);
        circle.clamp(ProcTexClamp::MirroredRepeat, ProcTexClamp::MirroredRepeat);
        circle.combiner(ProcTexMap::Sqrt2, Some(ProcTexMap::Sqrt2));
        circle.filter(ProcTexFilter::Linear);
        let step = ProcTexTable::new(&core::array::from_fn(
            |index| {
                if index < 127 { 1.0 } else { 0.0 }
            },
        ));

        Ok(Self {
            program: Arc::new(program),
            attributes,
            vertices: Buffer::zeroed(max_objects * VERTICES_PER_OBJECT)?,
            vertex_count: 0,
            indices: IndexBuffer::with_capacity(max_objects * INDICES_PER_OBJECT)?,
            drawn: 0,
            frame: None,
            blend: (blend, Arc::new(ramp)),
            circle: (circle, Arc::new(step)),
            table: None,
            mode: Mode::Solid,
            texture: None,
            dirty: Dirty::ALL,
            projection: Mat4::IDENTITY,
            view: Mat4::IDENTITY,
            fade: Color::TRANSPARENT,
            tint_mode: TintMode::Solid,
        })
    }

    /// Starts to draw in the current frame.
    ///
    /// This calls [`Canvas::prepare`] if another shader program is bound. Call it yourself if
    /// you have changed other settings of the GPU.
    pub fn begin<'a>(&'a mut self, recorder: &'a mut Recorder) -> Result<Canvas<'a>> {
        let frame = Some(recorder.frame_number());
        if self.frame != frame {
            self.indices.clear(recorder.idle())?;
            self.vertex_count = 0;
            self.drawn = 0;
            self.frame = frame;
        }
        let mut programs = recorder.program().into_iter();
        let is_bound = programs.any(|program| Arc::ptr_eq(program, &self.program));
        let mut canvas = Canvas::new(self, recorder);
        if !is_bound {
            canvas.prepare()?;
        }
        Ok(canvas)
    }

    pub(crate) const fn table(&self, table: Table) -> &(ProcTex, Arc<ProcTexTable>) {
        match table {
            Table::Blend => &self.blend,
            Table::Circle => &self.circle,
        }
    }

    /// Sets the width and height of the scene in pixels. The screens need `tilted`, since they
    /// are mounted sideways. The sizes are then those of the render target, with the width of
    /// 240 first.
    #[doc(alias = "C2D_SceneSize")]
    pub fn set_scene_size(&mut self, width: u32, height: u32, tilted: bool) {
        const SCREEN_HEIGHT: u32 = 240;
        const WIDE: u32 = 800;
        let (near, far) = (1.0, -1.0);
        self.dirty.projection = true;
        self.projection = if tilted {
            let (mut width, height) = (height, width);
            // The wide mode of the top screen has narrow pixels, not more space.
            if height == SCREEN_HEIGHT && width == WIDE {
                width /= 2;
            }
            Mat4::orthographic_tilted(
                [0.0, width as f32],
                [height as f32, 0.0],
                [near, far],
                Handedness::Left,
            )
        } else {
            Mat4::orthographic(
                [0.0, width as f32],
                [height as f32, 0.0],
                [near, far],
                Handedness::Left,
            )
        };
    }

    /// The matrix that applies to all positions.
    #[doc(alias = "C2D_ViewSave")]
    pub const fn view(&self) -> &Mat4 {
        &self.view
    }

    const fn view_mut(&mut self) -> &mut Mat4 {
        self.dirty.view = true;
        &mut self.view
    }

    #[doc(alias = "C2D_ViewRestore")]
    pub const fn set_view(&mut self, view: Mat4) {
        *self.view_mut() = view;
    }

    #[doc(alias = "C2D_ViewReset")]
    pub const fn reset_view(&mut self) {
        self.set_view(Mat4::IDENTITY);
    }

    #[doc(alias = "C2D_ViewTranslate")]
    pub fn translate_view(&mut self, x: f32, y: f32) {
        self.view_mut().translate(x, y, 0.0, Side::Right);
    }

    /// Turns everything clockwise around the origin by an angle in radians.
    #[doc(alias = "C2D_ViewRotate")]
    pub fn rotate_view(&mut self, radians: f32) {
        self.view_mut().rotate_z(radians, Side::Right);
    }

    #[doc(alias = "C2D_ViewRotateDegrees")]
    pub fn rotate_view_degrees(&mut self, angle: f32) {
        self.rotate_view(degrees(angle));
    }

    /// Moves each point by its Y coordinate times `x` and by its X coordinate times `y`.
    #[doc(alias = "C2D_ViewShear")]
    pub fn shear_view(&mut self, x: f32, y: f32) {
        let mut shear = Mat4::IDENTITY;
        shear.rows[0].y = x;
        shear.rows[1].x = y;
        self.set_view(self.view * shear);
    }

    #[doc(alias = "C2D_ViewScale")]
    pub fn scale_view(&mut self, x: f32, y: f32) {
        self.view_mut().scale(x, y, 1.0);
    }

    /// Mixes everything with a color. Its alpha value is the strength, so
    /// [`Color::TRANSPARENT`] has no effect.
    #[doc(alias = "C2D_Fade")]
    pub const fn set_fade(&mut self, color: Color) {
        self.dirty.fade = true;
        self.fade = color;
    }

    /// Chooses how the tint of images works from now on.
    #[doc(alias = "C2D_SetTintMode")]
    pub const fn set_tint_mode(&mut self, mode: TintMode) {
        self.tint_mode = mode;
    }
}

/// Creates a render target that is shown on a screen.
///
/// `wide` doubles the width of the top screen, see
/// [`Screen::is_wide`](ctru::gfx::Screen::is_wide).
#[doc(alias = "C2D_CreateScreenTarget")]
pub fn create_screen_target(state: &mut State, output: Output, wide: bool) -> Result<RenderTarget> {
    let height = match output {
        Output::Bottom => 320,
        Output::TopLeft | Output::TopRight if wide => 800,
        Output::TopLeft | Output::TopRight => 400,
    };
    let target = RenderTarget::new(240, height, ColorFormat::Rgba8, Some(DepthFormat::Depth16))?;
    let flags = TransferFlags::default()
        .input_format(TransferFormat::Rgba8)
        .output_format(TransferFormat::Rgb8);
    state.set_output(output, Some((&target, flags)));
    Ok(target)
}
