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
- `3dsxtool` from [3dstools-oxide](https://github.com/homebrew-oxide/3dstools-oxide), and `tex3ds` from [tex3ds-oxide](https://github.com/homebrew-oxide/tex3ds-oxide) for your own images. devkitPro is not needed.

```sh
# 3dsxtool and tex3ds, into ~/.cargo/bin
cargo install --locked --git https://github.com/homebrew-oxide/3dstools-oxide tools3ds
cargo install --locked --git https://github.com/homebrew-oxide/tex3ds-oxide tex3ds
```

The crates are not on crates.io. A program takes them from GitHub:

```toml
[dependencies]
citro2d = { git = "https://github.com/homebrew-oxide/citro2d-oxide" }
citro3d = { git = "https://github.com/homebrew-oxide/citro3d-oxide" }
ctru = { git = "https://github.com/homebrew-oxide/libctru-oxide" }
```

Write them without a branch or revision, so that Cargo builds one copy of each.

## Quick start

Build the [shapes example](examples/shapes/src/main.rs):

```sh
# Get the library with its examples
git clone https://github.com/homebrew-oxide/citro2d-oxide
cd citro2d-oxide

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

To build against local checkouts of libctru-oxide and citro3d-oxide, pass `cargo --config <file>` with a `[patch."https://github.com/homebrew-oxide/<name>"]` table for each that names the paths of its crates, and do not commit the resulting `Cargo.lock`.

## Built with

- **Rust** nightly for the `armv6k-nintendo-3ds` target.
- [citro3d-oxide](https://github.com/homebrew-oxide/citro3d-oxide) for drawing and [libctru-oxide](https://github.com/homebrew-oxide/libctru-oxide) for the system.

## Contributing

Issues are welcome, and so are changes with a test. Run `cargo test` first. Commit subjects follow [Conventional Commits](https://www.conventionalcommits.org/).

## License

[Zlib](LICENSE), the license of citro2d. [NOTICE](NOTICE) names the upstream version.

## Acknowledgments

The design and behavior come from [citro2d](https://github.com/devkitPro/citro2d) by fincs and its contributors.
