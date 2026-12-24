// SPDX-License-Identifier: Zlib
//! Draws shapes, images and text, reads the pixels back and compares them. Every check is a line
//! in the debug output, and the last one is "features: ok" if all is well. The top screen then
//! turns green, or red. START exits.

#![cfg_attr(target_os = "horizon", no_std, no_main)]

extern crate alloc;

use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use citro2d::{Canvas, Color, DEFAULT_MAX_OBJECTS, Font, Renderer, create_screen_target};
use citro3d::{Buffer, Context, DEFAULT_COMMAND_BUFFER_SIZE, FrameFlags, Output, RenderTarget};
use ctru::app::App;
use ctru::gfx::Gfx;
use ctru::gpu::gx::{ListFlags, TransferFlags, TransferFormat};
use ctru::gpu::{ColorFormat, DepthFormat};
use ctru::services::hid::Keys;
use ctru::stdio::{self, DebugDevice};

mod images;
mod screens;
mod shapes;
mod text;

#[cfg(target_os = "horizon")]
ctru::entry!(main);

/// Width and height of the target that the checks draw into.
const SIZE: usize = 128;

const RED: Color = Color::rgb(0xFF, 0, 0);
const GREEN: Color = Color::rgb(0, 0xFF, 0);
const BLUE: Color = Color::rgb(0, 0, 0xFF);

/// What the target is cleared with, as `0xRRGGBBAA`.
const EMPTY: u32 = 0x0000_00FF;

/// The pixels of the target after a frame.
struct Picture(Vec<u32>);

impl Picture {
    /// A pixel as `0xRRGGBBAA`, counted from the upper left corner.
    fn get(&self, x: usize, y: usize) -> u32 {
        self.0[y * SIZE + x]
    }
}

/// Whether no color differs by more than the rounding of the combiner. Alpha is left out,
/// since it is blended too.
fn close(a: u32, b: u32) -> bool {
    let channels = a.to_be_bytes().into_iter().zip(b.to_be_bytes());
    channels
        .into_iter()
        .take(3)
        .all(|(a, b)| a.abs_diff(b) <= 5)
}

#[derive(Default)]
struct Report {
    failed: usize,
}

impl Report {
    fn line(&mut self, name: &str, ok: bool, details: &str) {
        if ok {
            ctru::eprintln!("{name}: ok");
        } else {
            self.failed += 1;
            ctru::eprintln!("{name}: FAIL {details}");
        }
    }

    /// Compares pixels of a picture with what is expected at them.
    fn pixels(
        &mut self,
        name: &str,
        picture: citro3d::Result<Picture>,
        at: &[(usize, usize, u32)],
    ) {
        let picture = match picture {
            Ok(picture) => picture,
            Err(error) => return self.line(name, false, &format!("{error}")),
        };
        let wrong: Vec<String> = at
            .iter()
            .filter(|&&(x, y, color)| !close(picture.get(x, y), color))
            .map(|&(x, y, color)| format!("({x},{y}) {:08X} not {color:08X}", picture.get(x, y)))
            .take(4)
            .collect();
        self.line(name, wrong.is_empty(), &wrong.join(", "));
    }
}

/// The context with everything that the checks share.
struct Bench {
    context: Context,
    renderer: Renderer,
    canvas: RenderTarget,
    pixels: Buffer<u32>,
}

impl Bench {
    fn new(context: Context) -> citro3d::Result<Self> {
        let depth = Some(DepthFormat::Depth16);
        Ok(Self {
            context,
            renderer: Renderer::new(DEFAULT_MAX_OBJECTS)?,
            canvas: RenderTarget::new(SIZE as u16, SIZE as u16, ColorFormat::Rgba8, depth)?,
            pixels: Buffer::zeroed(SIZE * SIZE)?,
        })
    }

    /// Draws a frame into the cleared target and reads it back.
    fn read(
        &mut self,
        mut draws: impl FnMut(&mut Canvas<'_>) -> citro3d::Result,
    ) -> citro3d::Result<Picture> {
        let mut frame = self
            .context
            .begin_frame(FrameFlags::empty())
            .expect("the frame may wait");
        let mut canvas = self.renderer.begin(&mut frame)?;
        canvas.clear(&self.canvas, Color::BLACK)?;
        canvas.draw_on(&self.canvas)?;
        draws(&mut canvas)?;
        canvas.finish()?;
        let flags = TransferFlags::default()
            .input_format(TransferFormat::Rgba8)
            .output_format(TransferFormat::Rgba8);
        let size = [SIZE as u16; 2];
        frame.display_transfer(
            self.canvas.color_region(),
            size,
            &self.pixels.region(0..SIZE * SIZE),
            size,
            flags,
        )?;
        frame.finish(ListFlags::empty())?;
        let idle = self.context.wait();
        Ok(Picture(self.pixels.get(idle).to_vec()))
    }
}

fn main() {
    stdio::set_stderr(DebugDevice::Svc);
    if let Err(error) = run() {
        ctru::eprintln!("features: FAILED {error}");
    }
}

fn run() -> Result<(), Box<dyn core::error::Error>> {
    let mut app = App::new()?;
    let gfx = Gfx::with_defaults(&app.srv)?;
    let gpu = gfx.gpu.clone();
    let system = Font::system(app.applet.apt().service())?;
    let context = Context::new(&mut app.applet, gpu.clone(), DEFAULT_COMMAND_BUFFER_SIZE)?;
    let mut bench = Bench::new(context)?;
    let mut report = Report::default();

    for (name, check) in [
        (
            "shapes",
            shapes::shapes as fn(&mut Bench, &mut Report) -> citro3d::Result,
        ),
        ("views and fade", shapes::views),
        ("own draw calls", shapes::own_draws),
        ("full renderer", shapes::full),
        ("images and tints", images::tints),
        ("placing images", images::placing),
        ("canvas as image", images::render_to_texture),
        ("drops while drawing", images::drops),
        ("frames in flight", images::frames),
    ] {
        if let Err(error) = check(&mut bench, &mut report) {
            report.line(name, false, &format!("{error}"));
        }
    }
    text::loaded(&mut bench, &mut report)?;
    text::system(&mut bench, &mut report, &system)?;
    screens::check(&mut bench, &mut report, gfx.top, gfx.bottom)?;

    if report.failed == 0 {
        ctru::eprintln!("features: ok");
    } else {
        ctru::eprintln!("features: {} checks failed", report.failed);
    }

    let color = if report.failed == 0 {
        Color::rgb(0x20, 0xA0, 0x40)
    } else {
        Color::rgb(0xC0, 0x20, 0x20)
    };
    let context = &mut bench.context;
    let target = create_screen_target(context, Output::TopLeft, false)?;
    context.set_output(Output::TopRight, None);
    context.set_output(Output::Bottom, None);
    while app.applet.update(&gpu) {
        app.hid.scan();
        if app.hid.keys_down().contains(Keys::START) {
            break;
        }
        let Some(mut frame) = context.begin_frame(FrameFlags::SYNC_DRAW) else {
            continue;
        };
        let mut canvas = bench.renderer.begin(&mut frame)?;
        canvas.clear(&target, color)?;
        canvas.draw_on(&target)?;
        canvas.finish()?;
        frame.finish(ListFlags::empty())?;
    }
    Ok(())
}
