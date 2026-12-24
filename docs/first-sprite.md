# First sprite

This guide shows your own image on the top screen and moves it with the Circle Pad. It assumes that you can [build and run a program](https://github.com/homebrew-oxide/libctru-oxide/blob/main/docs/getting-started.md).

## Set up the project

Create a project as in that guide, with these dependencies:

```toml
[dependencies]
citro2d = { git = "https://github.com/homebrew-oxide/citro2d-oxide" }
citro3d = { git = "https://github.com/homebrew-oxide/citro3d-oxide" }
ctru = { git = "https://github.com/homebrew-oxide/libctru-oxide" }
```

## Convert the image

The GPU reads textures in its own layout. Put a PNG at `gfx/ball.png`, for example 32 by 32 pixels with transparency, and convert it with `tex3ds` from [tex3ds-oxide](https://github.com/homebrew-oxide/tex3ds-oxide):

```sh
cargo install --locked --git https://github.com/homebrew-oxide/tex3ds-oxide tex3ds
tex3ds --atlas -f rgba8888 -z auto -o src/sprites.t3x gfx/ball.png
```

Add more PNG files to the command to put them on the same sheet. They get the indices 0, 1 and so on, in that order.

## Write the program

`src/main.rs`:

```rust
#![no_std]
#![no_main]

use citro2d::{Color, DEFAULT_MAX_OBJECTS, Renderer, Sprite, SpriteSheet, create_screen_target};
use citro3d::{Context, DEFAULT_COMMAND_BUFFER_SIZE, FrameFlags, Output};
use ctru::app::App;
use ctru::gfx::Gfx;
use ctru::gpu::gx::ListFlags;
use ctru::services::hid::Keys;

ctru::entry!(main);

const SHEET: &[u8] = include_bytes!("sprites.t3x");

fn main() {
    run().expect("the scene is valid");
}

fn run() -> citro3d::Result {
    let mut app = App::new().expect("the system services are available");
    let gfx = Gfx::with_defaults(&app.srv).expect("the screens are available");
    let gpu = gfx.gpu.clone();
    let mut context = Context::new(&mut app.applet, gpu.clone(), DEFAULT_COMMAND_BUFFER_SIZE)?;
    context.attach_screen(gfx.top);
    let top = create_screen_target(&mut context, Output::TopLeft, false)?;
    let mut renderer = Renderer::new(DEFAULT_MAX_OBJECTS)?;

    // Loading a texture records GPU commands, so it needs a recorder.
    let sheet = context.transfer(|recorder| SpriteSheet::read(recorder, SHEET))?;
    let mut ball = Sprite::new(sheet.image(0).expect("the sheet has an image"));
    ball.set_center(0.5, 0.5);
    ball.set_position(200.0, 120.0);

    while app.applet.update(&gpu) {
        app.hid.scan();
        if app.hid.keys_down().contains(Keys::START) {
            break;
        }
        // The Circle Pad reports positive Y for up, the screen counts down.
        let pad = app.hid.circle();
        ball.translate(f32::from(pad.dx) / 40.0, -f32::from(pad.dy) / 40.0);

        let Some(mut frame) = context.begin_frame(FrameFlags::SYNC_DRAW) else {
            continue;
        };
        let mut canvas = renderer.begin(&mut frame)?;
        canvas.clear(&top, Color::rgb(0x18, 0x1C, 0x28))?;
        canvas.draw_on(&top)?;
        canvas.draw_sprite(&ball, None)?;
        canvas.finish()?;
        frame.finish(ListFlags::empty())?;
    }
    Ok(())
}
```

## Build and run

```sh
cargo build-3ds --release
3dsxtool target/armv6k-nintendo-3ds/release/my-app.elf my-app.3dsx
```

Open `my-app.3dsx` in Azahar. Your image is in the middle of the top screen. The Circle Pad moves it, and START exits.

## What happens

1. `create_screen_target` makes a render target and connects it to the screen.
2. `SpriteSheet::read` loads the sheet that `include_bytes!` built into the program.
3. `renderer.begin` gives a `Canvas` for the frame. `canvas.finish` sends the collected objects to the GPU.

[`examples/shapes`](../examples/shapes/src/main.rs) draws shapes and text with the system font.
