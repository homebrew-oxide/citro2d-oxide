// SPDX-License-Identifier: Zlib

use citro2d::{Color, CornerColors, Renderer};
use citro3d::Error;

use crate::{BLUE, Bench, EMPTY, GREEN, RED, Report};

pub fn shapes(bench: &mut Bench, report: &mut Report) -> citro3d::Result {
    let picture = bench.read(|canvas| {
        canvas.draw_rectangle([8.0, 8.0], [16.0, 16.0], 0.0, RED)?;
        let gradient = CornerColors {
            top_left: RED,
            top_right: GREEN,
            bottom_left: RED,
            bottom_right: GREEN,
        };
        canvas.draw_rectangle([0.0, 32.0], [128.0, 8.0], 0.0, gradient)?;
        canvas.draw_triangle(
            [
                ([48.0, 0.0], BLUE),
                ([80.0, 0.0], BLUE),
                ([64.0, 24.0], BLUE),
            ],
            0.0,
        )?;
        canvas.draw_line(([8.0, 56.0], GREEN), ([120.0, 56.0], GREEN), 4.0, 0.0)?;
        canvas.draw_circle([32.0, 96.0], 24.0, 0.0, Color::WHITE)?;
        canvas.draw_ellipse([64.0, 80.0], [56.0, 24.0], 0.0, BLUE)?;
        // Back to a mode without the procedural texture.
        canvas.draw_rectangle([104.0, 8.0], [16.0, 16.0], 0.5, GREEN)?;
        // A lower depth stays below although it comes later.
        canvas.draw_rectangle([112.0, 8.0], [16.0, 16.0], 0.25, RED)
    });
    let at = [
        (8, 8, 0xFF00_00FF),
        (23, 23, 0xFF00_00FF),
        (24, 24, EMPTY),
        (64, 35, 0x7F80_00FF),
        (64, 8, 0x0000_FFFF),
        (49, 20, EMPTY),
        (64, 55, 0x00FF_00FF),
        (64, 60, EMPTY),
        (32, 96, 0xFFFF_FFFF),
        (32, 74, 0xFFFF_FFFF),
        (12, 76, EMPTY),
        (92, 92, 0x0000_FFFF),
        (66, 82, EMPTY),
        (116, 16, 0x00FF_00FF),
        (124, 16, 0xFF00_00FF),
    ];
    report.pixels("shapes", picture, &at);
    Ok(())
}

pub fn views(bench: &mut Bench, report: &mut Report) -> citro3d::Result {
    let picture = bench.read(|canvas| {
        canvas.translate_view(64.0, 64.0);
        canvas.rotate_view_degrees(90.0);
        canvas.scale_view(2.0, 1.0);
        // From (8..16, 4..8) to the lower left of the middle.
        canvas.draw_rectangle([8.0, 4.0], [8.0, 4.0], 0.0, RED)?;
        canvas.reset_view();
        canvas.shear_view(1.0, 0.0);
        // Moved to the right by its Y coordinate.
        canvas.draw_rectangle([0.0, 16.0], [8.0, 4.0], 0.0, GREEN)?;
        canvas.reset_view();
        canvas.draw_rectangle([0.0, 0.0], [4.0, 4.0], 0.0, BLUE)
    });
    let at = [
        (58, 88, 0xFF00_00FF),
        (70, 88, EMPTY),
        (21, 17, 0x00FF_00FF),
        (4, 17, EMPTY),
        (2, 2, 0x0000_FFFF),
    ];
    report.pixels("views", picture, &at);

    bench.renderer.set_fade(Color::rgba(0, 0, 0xFF, 0x80));
    let picture = bench.read(|canvas| canvas.draw_rectangle([0.0; 2], [16.0; 2], 0.0, RED));
    report.pixels("fade", picture, &[(8, 8, 0x7F00_80FF)]);
    bench.renderer.set_fade(Color::TRANSPARENT);
    let picture = bench.read(|canvas| canvas.draw_rectangle([0.0; 2], [16.0; 2], 0.0, RED));
    report.pixels("fade off", picture, &[(8, 8, 0xFF00_00FF)]);
    Ok(())
}

/// Draw calls of citro3d in between, after which the canvas sets up the GPU again.
pub fn own_draws(bench: &mut Bench, report: &mut Report) -> citro3d::Result {
    let picture = bench.read(|canvas| {
        canvas.draw_circle([16.0, 16.0], 12.0, 0.0, RED)?;
        let recorder = canvas.recorder()?;
        for stage in 0..6 {
            *recorder.stage(stage) = citro3d::TexEnv::new();
        }
        recorder.effect().depth_test(
            true,
            ctru::gpu::TestFunction::Never,
            ctru::gpu::WriteMask::ALL,
        );
        canvas.prepare()?;
        canvas.draw_rectangle([64.0, 0.0], [16.0, 16.0], 0.0, GREEN)?;
        canvas.draw_circle([48.0, 16.0], 12.0, 0.0, BLUE)
    });
    let at = [
        (16, 16, 0xFF00_00FF),
        (72, 8, 0x00FF_00FF),
        (48, 16, 0x0000_FFFF),
        (38, 6, EMPTY),
    ];
    report.pixels("own draw calls", picture, &at);
    Ok(())
}

pub fn full(bench: &mut Bench, report: &mut Report) -> citro3d::Result {
    let shared = core::mem::replace(&mut bench.renderer, Renderer::new(2)?);
    let mut third = Ok(());
    let picture = bench.read(|canvas| {
        canvas.draw_rectangle([0.0, 0.0], [16.0; 2], 0.0, RED)?;
        canvas.draw_rectangle([32.0, 0.0], [16.0; 2], 0.0, GREEN)?;
        third = canvas.draw_rectangle([64.0, 0.0], [16.0; 2], 0.0, BLUE);
        Ok(())
    });
    bench.renderer = shared;
    report.line("full renderer", third == Err(Error::Full), "");
    let at = [(8, 8, 0xFF00_00FF), (40, 8, 0x00FF_00FF), (72, 8, EMPTY)];
    report.pixels("objects of a full renderer", picture, &at);
    Ok(())
}
