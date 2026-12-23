// SPDX-License-Identifier: Zlib
//! Compares command lists and vertices with those of citro2d.

mod expected;
mod shader;

use alloc::vec::Vec;
use core::array::from_fn;
use core::ops::Range;

use citro3d::math::Mat4;
use citro3d::tex3ds::{SubTexture, TextureFile};
use citro3d::{DEFAULT_COMMAND_BUFFER_SIZE, Error, Offline, Output, RenderTarget, Result, Texture};
use ctru::font::{Edges, GlyphPosition};
use ctru::gpu::gx::ListFlags;
use ctru::gpu::{ColorFormat, ShaderBinary, TextureFormat};

use crate::text::{Glyphs, Metrics, Placement};
use crate::*;

fn expected(name: &str) -> &'static [u32] {
    let entry = expected::EXPECTED.iter().find(|(entry, _)| *entry == name);
    entry.unwrap().1
}

/// The addresses in the commands of citro2d. Framebuffers and textures count in 8 bytes, and
/// vertices and indices from the start of VRAM.
const ADDRESSES: [Range<u32>; 9] = [
    0x0300_0000..0x0306_0000,
    0x0306_0000..0x030C_0000,
    0x0804_0000..0x0804_8000,
    0x8804_8000..0x8804_8C00,
    0x0400_9180..0x0400_9580,
    0x0400_9580..0x0400_95C0,
    0x0400_95C0..0x0400_95D0,
    0x0400_95D0..0x0400_95E0,
    0x0400_95E0..0x0400_95F0,
];

struct Scene {
    recorder: Offline,
    renderer: Renderer,
    target: RenderTarget,
    /// How far our addresses are from the ones in citro2d.
    distances: [Option<u32>; ADDRESSES.len()],
    mark: usize,
}

impl Scene {
    fn new() -> Self {
        let mut recorder = Offline::new(DEFAULT_COMMAND_BUFFER_SIZE).unwrap();
        let target = create_screen_target(&mut recorder, Output::TopLeft, false).unwrap();
        Self {
            recorder,
            renderer: Renderer::new(256).unwrap(),
            target,
            distances: [None; ADDRESSES.len()],
            mark: 0,
        }
    }

    /// A scene with a rectangle in it.
    fn started() -> Self {
        let mut scene = Self::new();
        let target = scene.target.clone();
        scene.draw("first", |canvas| {
            canvas.draw_on(&target)?;
            let colors = CornerColors {
                top_left: Color(0xFF00_00FF),
                top_right: Color(0xFF00_FF00),
                bottom_left: Color(0xFFFF_0000),
                bottom_right: Color(0x80FF_FFFF),
            };
            canvas.draw_rectangle([10.0, 20.0], [30.0, 40.0], 0.5, colors)
        });
        scene
    }

    /// Compares the commands that `draw` leads to.
    #[track_caller]
    fn draw(&mut self, name: &str, draw: impl FnOnce(&mut Canvas<'_>) -> Result) {
        let mut canvas = self.renderer.begin(&mut self.recorder).unwrap();
        draw(&mut canvas).unwrap();
        canvas.finish().unwrap();
        let words = &self.recorder.words()[self.mark..];
        self.mark += words.len();

        let expected = expected(name);
        for (position, (&word, &expected)) in words.iter().zip(expected).enumerate() {
            let is_same = word == expected || {
                let object = ADDRESSES.iter().position(|range| range.contains(&expected));
                let distance = word.wrapping_sub(expected);
                object
                    .is_some_and(|index| *self.distances[index].get_or_insert(distance) == distance)
            };
            assert!(
                is_same,
                "{name}: {word:08x} at {position}, not {expected:08x}"
            );
        }
        assert_eq!(words.len(), expected.len(), "{name}");
    }

    /// Compares all vertices and indices.
    #[track_caller]
    fn check_geometry(&mut self, name: &str) {
        let count = self.renderer.vertex_count;
        let vertices = &self.renderer.vertices.get(self.recorder.idle())[..count];
        let words: &[[u32; 8]] = bytemuck::cast_slice(vertices);
        let (expected_words, _) = expected(&std::format!("{name}_vertices")).as_chunks();
        for (index, (words, expected)) in words.iter().zip(expected_words).enumerate() {
            assert_eq!(words, expected, "{name}: vertex {index}");
        }
        assert_eq!(words.len(), expected_words.len());
        let indices = expected(&std::format!("{name}_indices"));
        let actual = self.renderer.indices.get(self.recorder.idle());
        let actual: Vec<u32> = actual.iter().map(|&index| index.into()).collect();
        assert_eq!(actual, indices);
    }
}

#[test]
fn shader_matches_picasso() {
    let binary = ShaderBinary::parse(bytemuck::cast_slice(shader::SHADER)).unwrap();
    let shader = crate::shader::vertex_shader();
    assert_eq!(binary.shaders, Vec::from([shader.clone()]));
    let location = |name| shader.uniform_location(name);
    assert_eq!(location("mdlvMtx"), Some(crate::shader::VIEW));
    assert_eq!(location("projMtx"), Some(crate::shader::PROJECTION));
}

#[test]
fn colors() {
    assert_eq!(Color::rgba(1, 2, 3, 4), Color(0x0403_0201));
    let color = Color::from_floats(-1.0, 0.5, 2.0, 0.999);
    assert_eq!(color, Color::rgba(0, 128, 255, 255));
}

#[test]
fn shapes() {
    let mut scene = Scene::started();
    scene.draw("solid", |canvas| {
        canvas.draw_triangle(
            [
                ([1.0, 2.0], Color(0xFF11_2233)),
                ([30.5, 4.0], Color(0xFF44_5566)),
                ([7.0, 80.25], Color(0xFF77_8899)),
            ],
            0.25,
        )?;
        let start = ([10.0, 10.0], Color(0xFF00_00FF));
        canvas.draw_line(start, ([100.0, 50.5], Color(0xFFFF_0000)), 3.0, 0.5)
    });
    let colors = |first| CornerColors {
        top_left: Color(first),
        top_right: Color(first + 1),
        bottom_left: Color(first + 2),
        bottom_right: Color(first + 3),
    };
    scene.draw("circle", |canvas| {
        canvas.draw_ellipse([5.0, 6.0], [70.0, 80.0], 0.1, colors(1))?;
        canvas.draw_ellipse([1.0, 2.0], [4.0, 5.0], 3.0, Color(6))?;
        canvas.draw_circle([50.0, 60.0], 12.5, 0.2, colors(5))?;
        canvas.draw_circle([50.0, 60.0], 7.0, 0.2, Color(9))
    });
    scene.draw("solid_again", |canvas| {
        canvas.draw_rectangle([1.0, 2.0], [4.0, 5.0], 3.0, Color(0xCAFE_BABE))
    });
    scene.check_geometry("shapes");
}

fn images() -> [Image; 2] {
    let area = SubTexture {
        width: 24,
        height: 16,
        left: 0.125,
        top: 0.75,
        right: 0.5,
        bottom: 0.25,
    };
    let turned = SubTexture {
        width: 20,
        height: 10,
        left: 0.25,
        top: 0.125,
        right: 0.75,
        bottom: 0.5,
    };
    let texture = Texture::new(64, 32, TextureFormat::Rgba8).unwrap();
    let small = Texture::new(16, 16, TextureFormat::La8).unwrap();
    [
        Image { texture, area },
        Image {
            texture: small,
            area: turned,
        },
    ]
}

#[test]
fn images_and_sprites() {
    const MODES: [(TintMode, &str); 7] = [
        (TintMode::Solid, "tint_solid"),
        (TintMode::Multiply, "tint_multiply"),
        (TintMode::Luma, "tint_luma"),
        (TintMode::Add, "tint_add"),
        (TintMode::Subtract, "tint_subtract"),
        (TintMode::InvertAdd, "tint_invert_add"),
        (TintMode::InvertSubtract, "tint_invert_subtract"),
    ];
    let mut scene = Scene::started();
    let [first, second] = images();
    let mut tint = ImageTint {
        corners: from_fn(|corner| Tint {
            color: Color(0xFF10_2030_u32.wrapping_mul(corner as u32 + 1)),
            blend: corner as f32 * 0.25,
        }),
    };
    for (index, (mode, name)) in MODES.into_iter().enumerate() {
        let index = index as f32;
        scene.draw(name, |canvas| {
            canvas.set_tint_mode(mode);
            let scale = [1.0 + index * 0.5, 2.0 - index * 0.75];
            let position = [index * 10.0, index * 20.0];
            canvas.draw_image_at(&first, position, 0.5, Some(&tint), scale)
        });
    }
    scene.draw("texture", |canvas| {
        canvas.set_tint_mode(TintMode::Solid);
        canvas.draw_image_at(&second, [1.0, 2.0], 0.5, None, [1.0; 2])?;
        let position = [100.0, 90.0];
        canvas.draw_image_rotated(&second, position, 0.25, 0.7, Some(&tint), [-1.5, 2.0])
    });
    scene.draw("sprites", |canvas| {
        let mut draw =
            |tint: &ImageTint| canvas.draw_image_at(&second, [1.0, 2.0], 0.0, Some(tint), [1.0; 2]);
        draw(&ImageTint::alpha(0.3))?;
        tint.set_top(Color(1), 0.1);
        tint.set_bottom(Color(2), 0.2);
        draw(&tint)?;
        tint.set_left(Color(3), 0.3);
        tint.set_right(Color(4), 0.4);
        draw(&tint)?;
        tint = ImageTint::plain(Color(5), 0.5);
        draw(&tint)?;

        let mut sprite = Sprite::new(second.clone());
        sprite.set_position(50.0, 60.0);
        sprite.set_center(0.5, 0.25);
        sprite.set_depth(0.75);
        sprite.rotate(0.5);
        sprite.rotate_degrees(45.0);
        canvas.draw_sprite(&sprite, None)?;
        sprite.set_scale(-2.0, 3.0);
        sprite.translate(-10.0, 5.0);
        canvas.draw_sprite(&sprite, Some(&tint))?;
        sprite.scale(0.5, -0.5);
        sprite.set_rotation_degrees(-30.0);
        canvas.draw_sprite(&sprite, None)?;
        sprite.set_center_raw(3.0, 4.0);
        sprite.set_rotation(0.0);
        canvas.draw_sprite(&sprite, None)
    });
    scene.check_geometry("images");
}

#[test]
fn view_and_scene() {
    let mut scene = Scene::started();
    let mut saved = Mat4::IDENTITY;
    let mut draw = |name, change: &mut dyn FnMut(&mut Canvas<'_>) -> Result| {
        scene.draw(name, |canvas| {
            change(canvas)?;
            canvas.draw_rectangle([1.0, 2.0], [4.0, 5.0], 3.0, Color(6))
        });
    };
    let mut set = |name, change: &mut dyn FnMut(&mut Renderer)| {
        draw(name, &mut |canvas| {
            change(canvas);
            Ok(())
        });
    };
    set("view_translate", &mut |view| {
        view.translate_view(10.0, 20.0)
    });
    set("view_scale", &mut |view| view.scale_view(2.0, 0.5));
    set("view_shear", &mut |view| {
        view.shear_view(0.25, -0.5);
        saved = *view.view();
    });
    set("view_rotate", &mut |view| {
        view.reset_view();
        view.rotate_view(0.5);
    });
    set("view_rotate_degrees", &mut |view| {
        view.rotate_view_degrees(90.0)
    });
    set("view_restore", &mut |view| view.set_view(saved));
    set("fade", &mut |view| view.set_fade(Color(0x8040_2010)));
    set("scene_bottom", &mut |view| {
        view.set_scene_size(240, 320, true)
    });
    set("scene_wide", &mut |view| {
        view.set_scene_size(240, 800, true)
    });
    set("scene_flat", &mut |view| {
        view.set_scene_size(128, 64, false)
    });
    set("scene_tilted", &mut |view| {
        view.set_scene_size(128, 64, true)
    });

    let target = scene.target.clone();
    let mut canvas = scene.renderer.begin(&mut scene.recorder).unwrap();
    canvas.clear(&target, Color(0x1122_3344)).unwrap();
    canvas
        .draw_rectangle([1.0, 2.0], [4.0, 5.0], 3.0, Color(6))
        .unwrap();
    let recorder = canvas.recorder().unwrap();
    recorder.split(ListFlags::empty());
    let queue = recorder.queue();
    let mut words: Vec<u32> = queue.iter().map(|command| command.kind().into()).collect();
    for fill in queue.iter().filter(|command| command.kind() == 2) {
        words.extend([fill.0[2], fill.0[5], fill.0[7]]);
    }
    assert_eq!(words, expected("clear"));
}

#[test]
fn only_shown_targets_are_tilted() {
    let mut scene = Scene::new();
    let other = RenderTarget::new(240, 400, ColorFormat::Rgba8, None).unwrap();
    let target = scene.target.clone();
    let mut canvas = scene.renderer.begin(&mut scene.recorder).unwrap();
    canvas.draw_on(&target).unwrap();
    let tilted = canvas.projection;
    canvas.draw_on(&other).unwrap();
    assert_ne!(canvas.projection, tilted);
    canvas.set_scene_size(240, 400, false);
    let flat = canvas.projection;
    canvas.draw_on(&other).unwrap();
    assert_eq!(canvas.projection, flat);
}

/// A made-up font. The positions only depend on the character.
fn find(character: char) -> GlyphPosition {
    let code = u32::from(character);
    GlyphPosition {
        sheet: (code % 3) as usize,
        x_offset: (code % 5) as f32 * 0.5,
        x_advance: (5 + code % 7) as f32,
        width: if character == ' ' {
            0.0
        } else {
            (4 + code % 6) as f32
        },
        texture: Edges {
            left: code as f32 / 256.0,
            top: code as f32 / 512.0,
            right: code as f32 / 128.0,
            bottom: code as f32 / 1024.0,
        },
        vertices: None,
    }
}

const METRICS: Metrics = Metrics {
    cell_height: 24,
    baseline: 20,
    line_feed: 27,
};

fn sheets() -> [Texture; 3] {
    [8, 16, 32].map(|width| {
        let mut texture = Texture::new(width, 8, TextureFormat::A4).unwrap();
        // The program for citro2d keeps the defaults of its textures.
        texture.set_border(0);
        texture
    })
}

/// The first and the last corner of each glyph.
fn places(glyphs: &Glyphs, placement: &Placement) -> Vec<u32> {
    let mut words = Vec::new();
    let result = glyphs.place(placement, |_, [x, y], [width, height]| {
        words.extend([x, y, x + width, y + height].map(f32::to_bits));
        Ok(())
    });
    result.unwrap();
    words
}

const TEXT: &str = " Hello, 3DS world!\n\nA  second line äあ of text\nend ";

#[test]
fn text_layout() {
    let mut glyphs = Glyphs::new(TEXT, 0, &METRICS, find);
    let [width, height] = glyphs.size(&METRICS, [0.5, 0.75]).map(f32::to_bits);
    let counts = [glyphs.lines(), glyphs.words() as u32, glyphs.len() as u32];
    let dimensions = expected("dimensions");
    assert_eq!([width, height], dimensions[..2]);
    assert_eq!(counts, dimensions[2..]);

    for sorted in ["", "_sorted"] {
        for (align, name) in [
            (Align::Left, "left"),
            (Align::Right, "right"),
            (Align::Center, "center"),
            (Align::Justified, "justified"),
        ] {
            for (wrap, wrapped) in [(None, ""), (Some(60.0), "_wrap")] {
                if align == Align::Justified && wrap.is_none() {
                    continue;
                }
                let style = TextStyle {
                    align,
                    at_baseline: matches!(align, Align::Right | Align::Justified),
                    wrap,
                    ..TextStyle::default()
                };
                let placement = Placement {
                    metrics: METRICS,
                    position: [100.0, 50.0],
                    scale: [0.5, 0.75],
                    style,
                };
                let name = std::format!("text_{name}{wrapped}{sorted}");
                assert_eq!(places(&glyphs, &placement), expected(&name), "{name}");
            }
        }
        glyphs.sort();
    }
}

fn placement(style: TextStyle) -> Placement {
    Placement {
        metrics: Metrics {
            cell_height: 30,
            ..METRICS
        },
        position: [10.0, 20.0],
        scale: [1.5, 1.0],
        style,
    }
}

const JUSTIFIED: TextStyle = TextStyle {
    color: Color::BLACK,
    align: Align::Justified,
    at_baseline: false,
    wrap: None,
};

#[test]
fn justified_text_ends_at_its_width() {
    let mut placement = placement(JUSTIFIED);
    let text = "one two three\nfour five";
    let glyphs = Glyphs::new(text, 0, &placement.metrics, find);
    assert_eq!(places(&glyphs, &placement), expected("text_justified"));

    placement.metrics = METRICS;
    let glyphs = Glyphs::new(text, 0, &METRICS, find);
    let [width, _] = glyphs.size(&METRICS, placement.scale);
    let words = places(&glyphs, &placement);
    let end = f32::from_bits(words[words.len() - 2]);
    assert!((end - (10.0 + width)).abs() < 1e-3);
}

#[test]
fn lines_with_a_number_can_be_aligned() {
    for wrap in [None, Some(40.0)] {
        for align in [Align::Left, Align::Right, Align::Center, Align::Justified] {
            let placement = placement(TextStyle {
                align,
                wrap,
                ..JUSTIFIED
            });
            let line = |number| {
                let glyphs = Glyphs::new("some words", number, &placement.metrics, find);
                places(&glyphs, &placement)
            };
            let height = f32::from(METRICS.line_feed);
            let mut moved = line(0);
            for y in moved.iter_mut().skip(1).step_by(2) {
                *y = (f32::from_bits(*y) + 3.0 * height).to_bits();
            }
            assert_eq!(line(3), moved);
        }
    }
}

#[test]
fn text_commands() {
    let mut scene = Scene::started();
    let metrics = METRICS;
    let glyphs = Glyphs::new("abcadg", 0, &metrics, find);
    let placement = Placement {
        metrics,
        position: [1.0, 2.0],
        scale: [1.0; 2],
        style: TextStyle::default(),
    };
    scene.draw("text_commands", |canvas| {
        canvas.draw_glyphs(&sheets(), &glyphs, &placement, 0.0)
    });
}

#[test]
fn text_vertices() {
    let mut scene = Scene::new();
    let glyphs = Glyphs::new(TEXT, 0, &METRICS, find);
    let placement = Placement {
        metrics: METRICS,
        position: [100.0, 50.0],
        scale: [0.5, 0.75],
        style: TextStyle {
            color: Color(0xFF33_6699),
            ..TextStyle::default()
        },
    };
    let target = scene.target.clone();
    let mut canvas = scene.renderer.begin(&mut scene.recorder).unwrap();
    canvas.draw_on(&target).unwrap();
    canvas
        .draw_glyphs(&sheets(), &glyphs, &placement, 0.5)
        .unwrap();
    drop(canvas);
    scene.check_geometry("text");
}

#[test]
fn full_buffers_stay_as_they_are() {
    let mut scene = Scene::new();
    scene.renderer = Renderer::new(2).unwrap();
    let target = scene.target.clone();
    let glyphs = Glyphs::new("abc", 0, &METRICS, find);
    let placement = placement(TextStyle::default());
    for _ in 0..2 {
        let mut canvas = scene.renderer.begin(&mut scene.recorder).unwrap();
        canvas.draw_on(&target).unwrap();
        let result = canvas.draw_glyphs(&sheets(), &glyphs, &placement, 0.0);
        assert_eq!(result, Err(Error::Full));
        let mut draw = || canvas.draw_rectangle([0.0; 2], [1.0; 2], 0.0, Color::WHITE);
        assert_eq!([draw(), draw(), draw()], [Ok(()), Ok(()), Err(Error::Full)]);
        canvas.finish().unwrap();
        // The next frame starts with empty buffers.
        scene.recorder.next_frame();
    }
    assert_eq!(Renderer::new(16385).unwrap_err(), Error::InvalidSize);
}

#[test]
fn all_vertices_have_an_index() {
    let mut scene = Scene::new();
    scene.renderer = Renderer::new(16384).unwrap();
    let target = scene.target.clone();
    let mut canvas = scene.renderer.begin(&mut scene.recorder).unwrap();
    canvas.draw_on(&target).unwrap();
    for _ in 0..16384 {
        canvas
            .draw_rectangle([0.0; 2], [1.0; 2], 0.0, Color::WHITE)
            .unwrap();
    }
    canvas.finish().unwrap();
}

#[test]
fn other_programs_need_new_settings() {
    let mut scene = Scene::started();
    let len = scene.recorder.words().len();
    let mut other = Renderer::new(1).unwrap();
    let draw = |renderer: &mut Renderer, recorder: &mut Offline| {
        let mut canvas = renderer.begin(recorder).unwrap();
        canvas
            .draw_rectangle([0.0; 2], [1.0; 2], 0.0, Color::WHITE)
            .unwrap();
        canvas.finish().unwrap();
    };
    draw(&mut scene.renderer, &mut scene.recorder);
    let short = scene.recorder.words().len() - len;
    draw(&mut other, &mut scene.recorder);
    let len = scene.recorder.words().len();
    draw(&mut scene.renderer, &mut scene.recorder);
    assert!(scene.recorder.words().len() - len > short);
}

#[test]
fn fade_applies_to_other_draw_calls() {
    let mut scene = Scene::started();
    let mut canvas = scene.renderer.begin(&mut scene.recorder).unwrap();
    canvas.set_fade(Color(0x8040_2010));
    canvas.prepare().unwrap();
    let prepared = *canvas.recorder().unwrap().stage(5);
    canvas
        .draw_rectangle([0.0; 2], [1.0; 2], 0.0, Color::WHITE)
        .unwrap();
    assert_eq!(*canvas.recorder().unwrap().stage(5), prepared);
}

#[test]
fn sheets_have_a_transparent_border() {
    let [Image { texture, area }, _] = images();
    let file = TextureFile {
        texture: texture.clone(),
        images: Vec::from([area]),
    };
    let mut sheet = SpriteSheet::from(file);
    assert_eq!((sheet.len(), sheet.image(1)), (1, None));
    let image = sheet.image(0).unwrap();
    assert_ne!(image.texture, texture);
    assert_eq!(image.area, area);
    sheet.texture_mut().set_border(0xFF);
    assert_ne!(sheet.image(0), Some(image));
}
