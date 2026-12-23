// SPDX-License-Identifier: Zlib
//! Shapes and text on both screens.
#![cfg_attr(target_os = "horizon", no_std, no_main)]

use citro2d::{
    Align, Color, CornerColors, DEFAULT_MAX_OBJECTS, Font, Renderer, Text, TextStyle,
    create_screen_target,
};
use citro3d::{Context, DEFAULT_COMMAND_BUFFER_SIZE, FrameFlags, Output};
use ctru::app::App;
use ctru::errf;
use ctru::gfx::Gfx;
use ctru::gpu::gx::ListFlags;
use ctru::services::hid::Keys;

#[cfg(target_os = "horizon")]
ctru::entry!(main);

const BACKGROUND: Color = Color::rgb(0x18, 0x1C, 0x28);
const RED: Color = Color::rgb(0xE8, 0x50, 0x50);
const GREEN: Color = Color::rgb(0x58, 0xC8, 0x70);
const BLUE: Color = Color::rgb(0x50, 0x88, 0xE8);
const YELLOW: Color = Color::rgb(0xF0, 0xC8, 0x48);

fn main() {
    let mut app = match App::new() {
        Ok(app) => app,
        Err(error) => {
            let _ = errf::throw_result(error);
            return;
        }
    };
    let gfx = match Gfx::with_defaults(&app.srv) {
        Ok(gfx) => gfx,
        Err(error) => {
            let _ = errf::throw_result(error);
            return;
        }
    };
    let font = Font::system(app.applet.apt().service()).expect("the system has a font");
    draw(&mut app, gfx, &font).expect("the scene is valid");
}

fn draw(app: &mut App, gfx: Gfx, font: &Font) -> citro3d::Result {
    let gpu = gfx.gpu.clone();
    let mut context = Context::new(&mut app.applet, gpu.clone(), DEFAULT_COMMAND_BUFFER_SIZE)?;
    context.attach_screen(gfx.top);
    context.attach_screen(gfx.bottom);
    let top = create_screen_target(&mut context, Output::TopLeft, false)?;
    let bottom = create_screen_target(&mut context, Output::Bottom, false)?;

    let mut renderer = Renderer::new(DEFAULT_MAX_OBJECTS)?;
    let title = Text::new(font, "Shapes and text");
    let help = Text::new(
        font,
        "Every letter is an image from the font of the system.\nPress START to exit.",
    );

    let mut angle = 0.0;
    while app.applet.update(&gpu) {
        app.hid.scan();
        if app.hid.keys_down().contains(Keys::START) {
            break;
        }
        let Some(mut frame) = context.begin_frame(FrameFlags::SYNC_DRAW) else {
            continue;
        };
        let mut canvas = renderer.begin(&mut frame)?;

        canvas.clear(&top, BACKGROUND)?;
        canvas.draw_on(&top)?;
        let gradient = CornerColors {
            top_left: RED,
            top_right: YELLOW,
            bottom_left: BLUE,
            bottom_right: GREEN,
        };
        canvas.draw_rectangle([30.0, 80.0], [90.0, 90.0], 0.0, gradient)?;
        canvas.draw_triangle(
            [
                ([200.0, 80.0], RED),
                ([155.0, 170.0], GREEN),
                ([245.0, 170.0], BLUE),
            ],
            0.0,
        )?;
        canvas.draw_line(([30.0, 60.0], RED), ([370.0, 60.0], BLUE), 3.0, 0.0)?;
        canvas.draw_circle([325.0, 125.0], 45.0, 0.0, YELLOW)?;
        let style = TextStyle {
            color: Color::WHITE,
            align: Align::Center,
            ..TextStyle::default()
        };
        canvas.draw_text(&title, [200.0, 20.0], 0.0, [1.0; 2], &style)?;

        canvas.clear(&bottom, BACKGROUND)?;
        canvas.draw_on(&bottom)?;
        let style = TextStyle {
            color: Color::WHITE,
            wrap: Some(280.0),
            ..TextStyle::default()
        };
        canvas.draw_text(&help, [20.0, 20.0], 0.0, [0.6; 2], &style)?;
        canvas.translate_view(160.0, 170.0);
        canvas.rotate_view(angle);
        canvas.draw_rectangle([-25.0; 2], [50.0; 2], 0.0, gradient)?;
        canvas.reset_view();

        canvas.finish()?;
        frame.finish(ListFlags::empty())?;
        angle += 0.02;
    }
    Ok(())
}
