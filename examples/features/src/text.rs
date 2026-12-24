// SPDX-License-Identifier: Zlib

use alloc::format;
use alloc::vec::Vec;

use citro2d::{Align, Color, Font, Text, TextStyle};

use crate::{Bench, EMPTY, Report};

/// A font in which every letter is a block of 10 by 30 pixels, 12 pixels apart. Lines are 32
/// pixels apart and a space moves by 12.
fn font_file() -> Vec<u8> {
    // Where the parts of the file are.
    const SHEET: u32 = 0x34;
    const WIDTHS: u32 = SHEET + 24;
    const MAP: u32 = WIDTHS + 8 + 64 * 3;
    const TEXTURE: u32 = 0x200;
    const TEXTURE_SIZE: u32 = 64 * 512;

    let words = |file: &mut Vec<u8>, values: &[u32]| {
        file.extend(values.iter().flat_map(|value| value.to_le_bytes()));
    };
    let halves = |file: &mut Vec<u8>, values: &[u16]| {
        file.extend(values.iter().flat_map(|value| value.to_le_bytes()));
    };
    let mut file = Vec::from(*b"CFNT\xFF\xFE\x14\0\0\0\0\x03");
    words(&mut file, &[TEXTURE + TEXTURE_SIZE, 1]);
    file.extend_from_slice(b"FINF\x20\0\0\0");
    // Type, line feed, replacement glyph, width of other glyphs and encoding.
    file.extend_from_slice(&[1, 32, 0, 0, 0, 10, 12, 1]);
    words(&mut file, &[SHEET, WIDTHS, MAP]);
    file.extend_from_slice(&[30, 15, 24, 0]);
    // Cells of 15 by 30 pixels, 4 in a row and 16 rows on one texture in A8.
    file.extend_from_slice(&[15, 30, 24, 15]);
    words(&mut file, &[TEXTURE_SIZE]);
    halves(&mut file, &[1, 8, 4, 16, 64, 512]);
    words(&mut file, &[TEXTURE]);
    // Glyphs 0 to 63 stand for the characters from the space on. The space has no width.
    halves(&mut file, &[0, 63]);
    words(&mut file, &[0]);
    file.extend_from_slice(&[0, 0, 12]);
    for _ in 1..64 {
        file.extend_from_slice(&[0, 10, 12]);
    }
    halves(&mut file, &[0x20, 0x5F, 0, 0]);
    words(&mut file, &[0]);
    halves(&mut file, &[0]);
    file.resize(TEXTURE as usize, 0);
    file.resize((TEXTURE + TEXTURE_SIZE) as usize, 0xFF);
    file
}

const W: u32 = 0xFFFF_FFFF;

/// Draws one text and compares pixels.
fn draw(
    bench: &mut Bench,
    report: &mut Report,
    name: &str,
    text: &Text,
    (position, scale, style): ([f32; 2], f32, TextStyle),
    at: &[(usize, usize, u32)],
) {
    let style = TextStyle {
        color: Color::WHITE,
        ..style
    };
    let picture = bench.read(|canvas| canvas.draw_text(text, position, 0.0, [scale; 2], &style));
    report.pixels(name, picture, at);
}

/// A font from memory of the program, as from a file.
pub fn loaded(bench: &mut Bench, report: &mut Report) -> citro3d::Result {
    let font = match Font::read(font_file().as_slice()) {
        Ok(font) => font,
        Err(error) => {
            report.line("loaded font", false, &format!("{error}"));
            return Ok(());
        }
    };
    let style = TextStyle::default();
    let aligned = |align| TextStyle { align, ..style };

    let text = Text::new(&font, "AB\nC");
    let at = [
        (9, 14, W),
        (15, 14, EMPTY),
        (21, 14, W),
        (27, 14, EMPTY),
        (9, 40, W),
        (21, 40, EMPTY),
    ];
    draw(bench, report, "text", &text, ([4.0, 0.0], 1.0, style), &at);
    let at = [
        (2, 2, W),
        (18, 58, W),
        (22, 2, EMPTY),
        (26, 2, W),
        (2, 68, W),
    ];
    draw(
        bench,
        report,
        "scaled text",
        &text,
        ([0.0; 2], 2.0, style),
        &at,
    );
    let at = [
        (79, 14, W),
        (89, 14, EMPTY),
        (76, 14, EMPTY),
        (95, 40, W),
        (101, 40, EMPTY),
    ];
    let right = aligned(Align::Right);
    draw(
        bench,
        report,
        "right aligned text",
        &text,
        ([100.0, 0.0], 1.0, right),
        &at,
    );
    let at = [
        (56, 14, W),
        (68, 14, W),
        (50, 14, EMPTY),
        (64, 40, W),
        (57, 40, EMPTY),
    ];
    let center = aligned(Align::Center);
    draw(
        bench,
        report,
        "centered text",
        &text,
        ([64.0, 0.0], 1.0, center),
        &at,
    );
    let baseline = TextStyle {
        at_baseline: true,
        ..style
    };
    draw(
        bench,
        report,
        "text on the baseline",
        &text,
        ([0.0, 24.0], 1.0, baseline),
        &[(4, 28, W), (4, 31, EMPTY)],
    );

    let wrapped = TextStyle {
        wrap: Some(30.0),
        ..style
    };
    let words = Text::new(&font, "AA AA");
    let at = [
        (4, 14, W),
        (16, 14, W),
        (40, 14, EMPTY),
        (4, 46, W),
        (16, 46, W),
    ];
    draw(
        bench,
        report,
        "wrapped text",
        &words,
        ([0.0; 2], 1.0, wrapped),
        &at,
    );

    let spread = Text::new(&font, "A A\nAAAA");
    let justified = aligned(Align::Justified);
    let at = [
        (4, 14, W),
        (43, 14, W),
        (16, 14, EMPTY),
        (28, 14, EMPTY),
        (16, 46, W),
    ];
    draw(
        bench,
        report,
        "justified text",
        &spread,
        ([0.0; 2], 1.0, justified),
        &at,
    );

    // The font and the text are dropped before the GPU draws.
    let mut fonts = Some((font, text));
    let mut frame = bench
        .context
        .begin_frame(citro3d::FrameFlags::empty())
        .expect("the frame may wait");
    let mut canvas = bench.renderer.begin(&mut frame)?;
    canvas.clear(&bench.canvas, Color::BLACK)?;
    canvas.draw_on(&bench.canvas)?;
    if let Some((_, text)) = fonts.take() {
        let style = TextStyle {
            color: Color::WHITE,
            ..style
        };
        canvas.draw_text(&text, [4.0, 0.0], 0.0, [1.0; 2], &style)?;
    }
    canvas.finish()?;
    let region = bench.pixels.region(0..bench.pixels.len());
    let flags = ctru::gpu::gx::TransferFlags::default()
        .input_format(ctru::gpu::gx::TransferFormat::Rgba8)
        .output_format(ctru::gpu::gx::TransferFormat::Rgba8);
    frame.display_transfer(
        bench.canvas.color_region(),
        [128; 2],
        &region,
        [128; 2],
        flags,
    )?;
    frame.finish(ctru::gpu::gx::ListFlags::FLUSH)?;
    let idle = bench.context.wait();
    let picture = crate::Picture(bench.pixels.get(idle).to_vec());
    report.pixels("dropped font", Ok(picture), &[(9, 14, W), (15, 14, EMPTY)]);
    Ok(())
}

/// The font of the system, whose letters are not known here: they have to be inside of the size
/// of the text.
pub fn system(bench: &mut Bench, report: &mut Report, font: &Font) -> citro3d::Result {
    let text = Text::new(font, "Hello");
    let [width, height] = text.size([1.0; 2]);
    let style = TextStyle {
        color: Color::WHITE,
        ..TextStyle::default()
    };
    let picture =
        bench.read(|canvas| canvas.draw_text(&text, [8.0, 8.0], 0.0, [1.0; 2], &style))?;
    let (mut inside, mut outside) = (0, 0);
    for y in 0..crate::SIZE {
        for x in 0..crate::SIZE {
            if picture.get(x, y) == EMPTY {
                continue;
            }
            let is_inside = (7.0..9.0 + width).contains(&(x as f32))
                && (7.0..9.0 + height).contains(&(y as f32));
            if is_inside {
                inside += 1;
            } else {
                outside += 1;
            }
        }
    }
    report.line(
        "text in the font of the system",
        inside > 200 && outside == 0,
        &format!("{inside} pixels inside and {outside} outside of {width} by {height}"),
    );
    Ok(())
}
