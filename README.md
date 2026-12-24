# citro2d-oxide

[![Sponsor](https://img.shields.io/badge/Sponsor-DevYukine-EA4AAA?logo=githubsponsors&logoColor=white)](https://github.com/sponsors/DevYukine)

citro2d-oxide is a 2D graphics library for the Nintendo 3DS, a Rust rewrite of [citro2d](https://github.com/devkitPro/citro2d) and not a binding to it.

[Features](#supported-features) · [Install](#install) · [Quick start](#quick-start) · [Documentation](#documentation)

## Supported features

| Area | What is there |
|---|---|
| Shapes | Triangles, lines, rectangles, ellipses and circles with a color per corner |
| Images | `Image`, `DrawParams`, scaling, flipping and rotation |
| Sprites | `Sprite` and `SpriteSheet` from `tex3ds` files |
| Tints | Seven tint modes, a tint per corner |
| Text | `Text`, `Font`: system, region and BCFNT fonts, alignment and word wrap |
| Scene | Depth order, views (move, rotate, scale, shear), screen fade |
| Screens | Top and bottom, stereoscopic 3D and wide mode |
| Mixing with 3D | `Canvas::recorder` for your own [citro3d-oxide](https://github.com/homebrew-oxide/citro3d-oxide) draw calls |

The crate has no `unsafe` code.

## Install

You need:

- [rustup](https://rustup.rs/). It reads `rust-toolchain.toml` and installs the nightly toolchain.
- `3dsxtool` from the devkitPro package `3dstools`, and `tex3ds` for your own images.

The crates are not on crates.io. Dependencies are paths, so these have to lie next to each other:

```text
work/
  libctru-oxide/
  citro3d-oxide/
  citro2d-oxide/
  my-app/
```

## Quick start

Build the [shapes example](examples/shapes/src/main.rs) in `citro2d-oxide`:

```sh
# Build the example
cargo build-3ds --release -p shapes

# Pack it for the Homebrew Launcher and emulators
3dsxtool target/armv6k-nintendo-3ds/release/shapes.elf shapes.3dsx
```

Open `shapes.3dsx` in [Azahar](https://azahar-emu.org/). To draw your own image, follow [First sprite](docs/first-sprite.md).

The library is tested in the Azahar emulator and has not run on a real console. It holds at most 16384 objects per frame.

## Documentation

| Guide | Contents |
|---|---|
| [Docs index](docs/README.md) | Every guide |
| [First sprite](docs/first-sprite.md) | From a PNG to a sprite that you can move |
| [Differences from citro2d](docs/differences.md) | What to write instead of the C calls, what behaves differently |

## Development

```sh
cargo test
```

The tests run on your computer and need no console. The [features example](examples/features/src/main.rs) draws on a console or in an emulator, reads the pixels back and ends with `features: ok`.

## Built with

- **Rust** nightly for the `armv6k-nintendo-3ds` target.
- [citro3d-oxide](https://github.com/homebrew-oxide/citro3d-oxide) for drawing and [libctru-oxide](https://github.com/homebrew-oxide/libctru-oxide) for the system.

## Contributing

Issues are welcome, and so are changes with a test. Run `cargo test` first. Commit subjects follow [Conventional Commits](https://www.conventionalcommits.org/).

## License

[Zlib](LICENSE), the license of citro2d. [NOTICE](NOTICE) names the upstream version.

## Acknowledgments

The design and behavior come from [citro2d](https://github.com/devkitPro/citro2d) by fincs and its contributors.
