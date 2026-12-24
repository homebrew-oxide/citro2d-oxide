// SPDX-License-Identifier: Zlib

use alloc::format;
use alloc::vec::Vec;
use core::f32::consts::FRAC_PI_2;

use citro2d::{Color, DrawParams, Image, ImageTint, Sprite, SpriteSheet, TintMode};
use citro3d::tex3ds::SubTexture;
use citro3d::{FrameFlags, RenderTarget, Texture};
use ctru::gpu::gx::ListFlags;
use ctru::gpu::{ColorFormat, DepthFormat, TextureFace, TextureFormat};

use crate::{BLUE, Bench, EMPTY, GREEN, RED, Report};

/// The color of the first image, and of its four quarters those of the second one.
const PLAIN: Color = Color::rgb(0x80, 0x40, 0xC0);

/// A tex3ds file of 64 by 64 pixels with two images of 32 by 32: one in one color, and one with
/// red, green, blue and white quarters.
fn sheet_file() -> Vec<u8> {
    // Two images, a flat texture of 64 by 64 pixels in RGBA8 without other levels.
    let mut file = Vec::from([2, 0, 3 | 3 << 3, TextureFormat::Rgba8 as u8, 0]);
    // Size, then left, top, right and bottom in units of 1/1024. The top of the texture is 1.
    for value in [32_u16, 32, 0, 1024, 512, 512, 32, 32, 512, 1024, 1024, 512] {
        file.extend_from_slice(&value.to_le_bytes());
    }
    // The type of the compression, which is none, and the size.
    file.extend_from_slice(&((64 * 64 * 4_u32) << 8).to_le_bytes());
    // Pixels come in blocks of 8 by 8, each in Z order.
    for index in 0..64 * 64 {
        let (block, texel) = (index / 64, index % 64);
        let bit = |position: usize| texel >> position & 1;
        let x = block % 8 * 8 + (bit(0) | bit(2) << 1 | bit(4) << 2);
        let y = block / 8 * 8 + (bit(1) | bit(3) << 1 | bit(5) << 2);
        let color = match (x, y) {
            (0..32, _) => PLAIN,
            (32..48, 0..16) => RED,
            (48.., 0..16) => GREEN,
            (32..48, _) => BLUE,
            _ => Color::WHITE,
        };
        // Alpha is the first byte of a texel and red the last one.
        file.extend_from_slice(&color.0.swap_bytes().to_le_bytes());
    }
    file
}

fn sheet(bench: &mut Bench) -> citro3d::Result<SpriteSheet> {
    let file = sheet_file();
    bench
        .context
        .transfer(|recorder| SpriteSheet::read(recorder, file.as_slice()))
}

pub fn tints(bench: &mut Bench, report: &mut Report) -> citro3d::Result {
    let sheet = sheet(bench)?;
    let image = sheet.image(0).expect("the sheet has two images");
    let tint = Color::rgb(0x20, 0x60, 0x40);
    for (mode, result) in [
        (TintMode::Solid, 0x2060_40FF_u32),
        (TintMode::Multiply, 0x1018_30FF),
        (TintMode::Luma, 0x0C25_19FF),
        (TintMode::Add, 0xA0A0_FFFF),
        (TintMode::Subtract, 0x6000_80FF),
        (TintMode::InvertAdd, 0x9FFF_7FFF),
        (TintMode::InvertSubtract, 0x5F5F_00FF),
    ] {
        bench.renderer.set_tint_mode(mode);
        let picture = bench.read(|canvas| {
            for (x, blend) in [(0.0, 1.0), (32.0, 0.5), (64.0, 0.0)] {
                let tint = ImageTint::plain(tint, blend);
                canvas.draw_image_at(&image, [x, 0.0], 0.0, Some(&tint), [1.0; 2])?;
            }
            canvas.draw_image_at(&image, [0.0, 32.0], 0.0, None, [1.0; 2])?;
            let alpha = ImageTint::alpha(0.5);
            canvas.draw_image_at(&image, [32.0, 32.0], 0.0, Some(&alpha), [1.0; 2])
        });
        // Halfway between the image and the tinted color.
        let half = u32::from_be_bytes(core::array::from_fn(|channel| {
            let full = u16::from(result.to_be_bytes()[channel]);
            let plain = u16::from(PLAIN.0.to_le_bytes()[channel]);
            ((full + plain) / 2) as u8
        }));
        // Adding and subtracting keep the alpha value of the image.
        let alpha = match mode {
            TintMode::Solid | TintMode::Multiply | TintMode::Luma => 0x4020_60FF,
            _ => 0x8040_C0FF,
        };
        let at = [
            (16, 16, result),
            (48, 16, half),
            (80, 16, 0x8040_C0FF),
            (16, 48, 0x8040_C0FF),
            (48, 48, alpha),
        ];
        report.pixels(&format!("tint {mode:?}"), picture, &at);
    }
    bench.renderer.set_tint_mode(TintMode::Solid);
    Ok(())
}

/// Colors of the upper left, upper right, lower left and lower right quarter of a square.
fn quarters(x: usize, y: usize, size: usize, colors: [u32; 4]) -> [(usize, usize, u32); 4] {
    let (near, far) = (size / 4, size * 3 / 4);
    [
        (x + near, y + near, colors[0]),
        (x + far, y + near, colors[1]),
        (x + near, y + far, colors[2]),
        (x + far, y + far, colors[3]),
    ]
}

const R: u32 = 0xFF00_00FF;
const G: u32 = 0x00FF_00FF;
const B: u32 = 0x0000_FFFF;
const W: u32 = 0xFFFF_FFFF;

pub fn placing(bench: &mut Bench, report: &mut Report) -> citro3d::Result {
    let sheet = sheet(bench)?;
    let image = sheet.image(1).expect("the sheet has two images");
    let picture = bench.read(|canvas| {
        canvas.draw_image_at(&image, [0.0, 0.0], 0.0, None, [1.0; 2])?;
        let flipped = DrawParams {
            position: [32.0, 0.0],
            size: [-32.0, 32.0],
            ..DrawParams::default()
        };
        canvas.draw_image(&image, &flipped, None)?;
        let flipped = DrawParams {
            position: [64.0, 0.0],
            size: [32.0, -32.0],
            ..DrawParams::default()
        };
        canvas.draw_image(&image, &flipped, None)?;
        canvas.draw_image_rotated(&image, [16.0, 48.0], 0.0, FRAC_PI_2, None, [1.0; 2])?;
        let mut sprite = Sprite::new(image.clone());
        sprite.set_center(0.5, 0.5);
        sprite.set_position(64.0, 64.0);
        sprite.set_scale(2.0, 2.0);
        canvas.draw_sprite(&sprite, None)
    });
    let mut at = Vec::new();
    at.extend(quarters(0, 0, 32, [R, G, B, W]));
    report.pixels(
        "image",
        picture.as_ref().map(clone).map_err(Clone::clone),
        &at,
    );
    // The second flipped image is drawn where the sprite does not cover it.
    let mut at = Vec::new();
    at.extend([(40, 8, G), (56, 8, R), (72, 8, B), (88, 8, W), (72, 24, R)]);
    report.pixels(
        "flipped images",
        picture.as_ref().map(clone).map_err(Clone::clone),
        &at,
    );
    let mut at = Vec::new();
    // Turned clockwise, the lower left quarter comes to the top.
    at.extend([(8, 40, B), (8, 56, W), (24, 40, R)]);
    report.pixels(
        "turned image",
        picture.as_ref().map(clone).map_err(Clone::clone),
        &at,
    );
    report.pixels("sprite", picture, &quarters(32, 32, 64, [R, G, B, W]));
    Ok(())
}

fn clone(picture: &crate::Picture) -> crate::Picture {
    crate::Picture(picture.0.clone())
}

/// Draws into a texture with the canvas, and then the texture. The texture changes every time
/// and stays bound in between.
pub fn render_to_texture(bench: &mut Bench, report: &mut Report) -> citro3d::Result {
    let texture = Texture::in_vram(64, 64, TextureFormat::Rgba8)?;
    // The canvas tests depth, and Azahar crashes when there is no depth buffer for that.
    let depth = Some(DepthFormat::Depth16);
    let target = RenderTarget::from_texture(&texture, TextureFace::FLAT, 0, depth)?;
    assert_eq!(target.format(), ColorFormat::Rgba8);
    let image = Image {
        texture,
        area: SubTexture {
            width: 64,
            height: 64,
            left: 0.0,
            top: 1.0,
            right: 1.0,
            bottom: 0.0,
        },
    };
    for (round, (color, expected)) in [(RED, R), (GREEN, G)].into_iter().enumerate() {
        let screen = bench.canvas.clone();
        let picture = bench.read(|canvas| {
            canvas.clear(&target, Color::WHITE)?;
            canvas.draw_on(&target)?;
            canvas.draw_rectangle([0.0, 0.0], [32.0, 16.0], 0.0, color)?;
            canvas.draw_on(&screen)?;
            canvas.draw_image_at(&image, [32.0, 32.0], 0.0, None, [1.0; 2])
        });
        let at = [
            (40, 36, expected),
            (80, 36, W),
            (40, 80, W),
            (16, 16, EMPTY),
        ];
        report.pixels(
            &format!("canvas as image, round {}", round + 1),
            picture,
            &at,
        );
    }
    Ok(())
}

pub fn drops(bench: &mut Bench, report: &mut Report) -> citro3d::Result {
    for round in 0..3 {
        let picture = bench.read(|canvas| {
            let file = sheet_file();
            let recorder = canvas.recorder()?;
            let sheet = SpriteSheet::read(recorder, file.as_slice())?;
            let image = sheet.image(1).expect("the sheet has two images");
            drop(sheet);
            canvas.draw_image_at(&image, [0.0, 0.0], 0.0, None, [1.0; 2])?;
            drop(image);
            // Another texture replaces the dropped one in the renderer.
            let recorder = canvas.recorder()?;
            let sheet = SpriteSheet::read(recorder, file.as_slice())?;
            let image = sheet.image(0).expect("the sheet has two images");
            canvas.draw_image_at(&image, [32.0, 0.0], 0.0, None, [1.0; 2])
        });
        let mut at = Vec::from(quarters(0, 0, 32, [R, G, B, W]));
        at.push((48, 16, 0x8040_C0FF));
        report.pixels(
            &format!("drops while drawing, round {}", round + 1),
            picture,
            &at,
        );
    }
    Ok(())
}

/// Frames one after another without a wait in the program, each with its own objects.
pub fn frames(bench: &mut Bench, report: &mut Report) -> citro3d::Result {
    const FRAMES: usize = 40;
    let target = RenderTarget::new(64, 64, ColorFormat::Rgba8, Some(DepthFormat::Depth16))?;
    let pictures = citro3d::Buffer::<u32>::zeroed(FRAMES * 4096)?;
    let color = |index: usize| Color::rgb((index * 6) as u8, 0, 0xFF);
    for index in 0..FRAMES {
        let mut frame = bench
            .context
            .begin_frame(FrameFlags::empty())
            .expect("the frame may wait");
        let mut canvas = bench.renderer.begin(&mut frame)?;
        canvas.draw_on(&target)?;
        canvas.draw_rectangle([0.0; 2], [64.0; 2], 0.0, color(index))?;
        canvas.finish()?;
        let flags = ctru::gpu::gx::TransferFlags::default()
            .input_format(ctru::gpu::gx::TransferFormat::Rgba8)
            .output_format(ctru::gpu::gx::TransferFormat::Rgba8);
        let region = pictures.region(index * 4096..(index + 1) * 4096);
        frame.display_transfer(target.color_region(), [64, 64], &region, [64, 64], flags)?;
        frame.finish(if index % 2 == 0 {
            ListFlags::FLUSH
        } else {
            ListFlags::empty()
        })?;
    }
    let idle = bench.context.wait();
    let wrong: Vec<usize> = (0..FRAMES)
        .filter(|&index| {
            let expected = color(index).0.swap_bytes();
            let picture = &pictures.get(idle)[index * 4096..(index + 1) * 4096];
            picture.iter().any(|&value| value != expected)
        })
        .collect();
    report.line("frames in flight", wrong.is_empty(), &format!("{wrong:?}"));
    Ok(())
}
