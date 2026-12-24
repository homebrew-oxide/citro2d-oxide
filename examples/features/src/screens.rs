// SPDX-License-Identifier: Zlib
//! Render targets that go to the screens: both eyes, the bottom screen and the wide mode.

use alloc::format;
use alloc::vec::Vec;

use citro2d::{Color, create_screen_target};
use citro3d::{FrameFlags, Output, RenderTarget};
use ctru::gfx::{Screen, ScreenId, Side};
use ctru::gpu::gx::ListFlags;

use crate::{Bench, Report};

const RED: Color = Color::rgb(0xC0, 0, 0);
const GREEN: Color = Color::rgb(0, 0xC0, 0);
const BLUE: Color = Color::rgb(0, 0, 0xC0);
const YELLOW: Color = Color::rgb(0xC0, 0xC0, 0);

/// Fills each target with a color and draws a white square near its upper left corner.
fn show(bench: &mut Bench, targets: &[(&RenderTarget, Color)]) -> citro3d::Result {
    // Twice, so that both framebuffers of a screen have the picture.
    for _ in 0..2 {
        let mut frame = bench
            .context
            .begin_frame(FrameFlags::SYNC_DRAW)
            .expect("the frame may wait");
        let mut canvas = bench.renderer.begin(&mut frame)?;
        for &(target, color) in targets {
            canvas.clear(target, color)?;
            canvas.draw_on(target)?;
            canvas.draw_rectangle([10.0, 20.0], [30.0, 40.0], 0.0, Color::WHITE)?;
        }
        canvas.finish()?;
        frame.finish(ListFlags::empty())?;
    }
    Ok(())
}

/// Compares pixels of a screen around the square. Wide pixels are half as wide, but positions
/// are the same.
fn compare(
    bench: &mut Bench,
    report: &mut Report,
    name: &str,
    (id, side): (ScreenId, Side),
    scale: usize,
    color: Color,
) {
    let Some(mut screen) = bench.context.screen(id) else {
        return report.line(name, false, "no screen");
    };
    let data = screen.framebuffer(side).data;
    // Columns of the screen go from the bottom to the top.
    let pixel = |x: usize, y: usize| {
        let start = (x * scale * 240 + (239 - y)) * 3;
        [data[start + 2], data[start + 1], data[start]]
    };
    let [red, green, blue, _] = color.0.to_le_bytes();
    let white = [0xFF; 3];
    let other = [red, green, blue];
    let got: Vec<[u8; 3]> = [
        (11, 21),
        (38, 58),
        (8, 21),
        (43, 21),
        (11, 18),
        (11, 62),
        (200, 200),
    ]
    .into_iter()
    .map(|(x, y)| pixel(x, y))
    .collect();
    let expected = [white, white, other, other, other, other, other];
    report.line(name, got == expected, &format!("{got:02X?}"));
}

pub fn check(
    bench: &mut Bench,
    report: &mut Report,
    top: Screen,
    bottom: Screen,
) -> citro3d::Result {
    let context = &mut bench.context;
    context.attach_screen(top);
    context.attach_screen(bottom);
    // The CPU must not have any of the framebuffer in its cache that the GPU writes.
    for id in [ScreenId::Top, ScreenId::Bottom] {
        let mut screen = context.screen(id).expect("the screen is attached");
        screen.set_3d(id == ScreenId::Top);
        let _ = screen.flush();
    }
    let left = create_screen_target(context, Output::TopLeft, false)?;
    let right = create_screen_target(context, Output::TopRight, false)?;
    let bottom = create_screen_target(context, Output::Bottom, false)?;
    show(bench, &[(&left, RED), (&right, GREEN), (&bottom, BLUE)])?;
    let top_left = (ScreenId::Top, Side::Left);
    compare(bench, report, "left eye", top_left, 1, RED);
    compare(
        bench,
        report,
        "right eye",
        (ScreenId::Top, Side::Right),
        1,
        GREEN,
    );
    compare(
        bench,
        report,
        "bottom screen",
        (ScreenId::Bottom, Side::Left),
        1,
        BLUE,
    );

    let context = &mut bench.context;
    context.set_output(Output::TopRight, None);
    let wide = create_screen_target(context, Output::TopLeft, true)?;
    let mut screen = context
        .screen(ScreenId::Top)
        .expect("the screen is attached");
    screen.set_wide(true);
    let _ = screen.flush();
    drop(screen);
    show(bench, &[(&wide, YELLOW)])?;
    compare(bench, report, "wide mode", top_left, 2, YELLOW);

    let mut screen = bench
        .context
        .screen(ScreenId::Top)
        .expect("the screen is attached");
    screen.set_wide(false);
    Ok(())
}
