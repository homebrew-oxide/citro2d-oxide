# Differences from citro2d

For people who know citro2d. Rust items carry the C name as a documentation alias, so you can search `cargo doc` for it.

## In C and here

| In C | Here |
|---|---|
| `C2D_Init`, `C2D_Fini` | `Renderer::new`, drop |
| `C2D_Prepare` | Done by `renderer.begin` if another program is bound |
| `C2D_CreateScreenTarget` | `create_screen_target`, with a `wide` parameter |
| `C2D_TargetClear` | `canvas.clear` |
| `C2D_SceneBegin` | `canvas.draw_on` |
| `C2D_Flush` | `canvas.flush` |
| `C2D_Color32` | `Color::rgba` |
| `C2D_SpriteSheetLoad` | `SpriteSheet::read` |
| `C2D_SpriteFromSheet` | `sheet.image(index)`, then `Sprite::new` |
| `C2D_DrawSprite` | `canvas.draw_sprite` |
| `C2D_TextBuf`, `C2D_TextParse` | `Text::new` |
| `C2D_DrawText` with flags | `canvas.draw_text` with a `TextStyle` |
| `C2D_FontLoadSystem` | `Font::for_region`, or `Font::system` |
| `C2D_ViewRotate` | `canvas.rotate_view` |
| `C2D_Fade` | `canvas.set_fade` |

## What behaves differently

- Draw calls return an error when the buffers are full.
- A `Renderer` holds at most 16384 objects, because indices have 16 bits.
- A `Text` owns its glyphs and grows. There is no text buffer to fill up.
- A texture whose settings changed is bound again.
- `Font::set_filter` also works for the font of the system.
- `Font::for_region` returns an error if the font cannot be loaded. It does not fall back to the system font.
- `canvas.prepare` can still be called by hand. Do so after you change GPU settings through `canvas.recorder`.

## Problems of citro2d that are not here

| citro2d | Problem there |
|---|---|
| `C2D_DrawText` | Writes behind the buffer when it is full |
| `C2D_Init` | Wraps around above 16384 objects |
| `C2D_TextParseLine` | Aligning or wrapping reads out of bounds for every line but the first |
| `C2D_AlignJustified` without wrapping | Applies the font scale twice, which shows with fonts other than the system font |
| `C2D_TextOptimize` | Compares addresses while the glyphs move |
