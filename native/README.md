# Toolbox native (GPUI prototype)

A prototype of Toolbox in 100% Rust with GPUI, to decide whether to convert the Tauri app. The JSON and Search pages
are ported. The Tauri app (`src/`, `src-tauri/`) is untouched and still the real app.

```bash
cargo run              # the window: Search first, the tool picker or Ctrl+2 / Ctrl+3 to switch
cargo test             # json rows, parse, search rows and kinds, i18n, storage, src-tauri's search modules
cargo clippy --all-targets
cargo build --release  # target/release/toolbox-native.exe
```

## How Zed structures a GPUI app (studied, not copied)

Zed is a Cargo workspace of about two hundred crates, layered from the framework up:

- `gpui` is the framework: `App`, windows, entities (`Entity<T>` views that implement `Render`), elements built with
  a Tailwind-like fluent API (`div().flex().gap_2()`), actions and key bindings.
- `ui` is the house component kit over `gpui`: small `RenderOnce` structs with builder methods (button, icon button,
  label, list item, tooltip, context menu), all painted from the active theme. A `prelude` re-exports what every
  view needs.
- `theme` holds the color tokens (`ThemeColors`, status colors, syntax colors) as a global, read through a trait on
  `App` (`cx.theme()`), with light and dark families loaded from JSON.
- `assets` and `icons` embed SVG icons, fonts and keymaps in the binary; an icon is an enum variant, not a path
  string.
- `workspace` is the shell: panes, docks, status bar, and the traits a feature implements to live in it (an item, a
  panel).
- Feature crates (`project_panel`, `search`, `terminal_view`…) each expose `init(cx)`, which registers their actions
  and settings, and views the shell places. The `zed` binary crate wires everything: it builds the application,
  loads settings, themes and keymaps, calls every `init`, and opens the window.
- Tests run views headless with a test app context.

Zed's `ui`, `theme`, `workspace` and `editor` are GPL-3.0. Only `gpui` is Apache-2.0. This prototype takes the
layering above and uses `gpui-component` (Apache-2.0, shadcn-inspired) where Zed has its `ui` crate.

## Proposed structure for Toolbox

```
native/
├── crates/app/          # the binary: window, activity bar, page switching (one enum variant per page), icons
├── crates/theme/        # the tokens of src/index.css per mode, painted onto gpui-component's theme
├── crates/i18n/         # t() and t_with() over src/i18n/locales/pt-BR.json, the web UI's own file
├── crates/core/         # src-tauri's plain modules (search, file_kind, open, preview), included by #[path]
├── crates/storage/      # the settings the web UI keeps in localStorage, in %LOCALAPPDATA%\Toolbox\native-settings.json
├── crates/json-page/    # one crate per utility: its view and its logic, logic unit-tested without a window
├── crates/search-page/
└── (later)
    ├── crates/ui/       # our own components where gpui-component's differ from shadcn (tool button, search input)
    └── crates/<page>-page/  # debugger, decoder, ports, compare
```

`core` includes the src-tauri files in place, so both apps run the same search while both exist; once Tauri goes,
the files move into `core`.

- A page crate knows nothing of the shell: it exports one view (`JsonPage`) the app places. Its pure logic lives in
  its own module with unit tests (`rows.rs`, `parse.rs`), as `json-rows.ts` does today.
- Colors only come from `toolbox_theme::Palette` (`cx.palette()`), sizes are written in the web UI's rem units, so a
  class like `gap-1.5` reads as `0.375 * REM`.
- Text the user reads goes through `toolbox_i18n::t`, from the same `pt-BR.json` as the web UI while both apps
  exist.
- An icon a page draws is listed once in `app/src/assets.rs`, so only those SVGs are embedded.

## Measurements (2026-12-05, this machine, JSON page)

| | Tauri (`npm run desktop:portable`) | GPUI (`cargo build --release`) |
| --- | --- | --- |
| Release exe | 16.6 MB, all six pages | 27.8 MB, the JSON page only (stripped, thin LTO) |
| Processes | 7 (toolbox.exe + WebView2) | 1 |
| Memory, JSON page with a document open | ~240 MB private, ~425 MB working set (summed) | ~75 MB private, ~67 MB working set |
| Cold release build | 4 min (Vite + cargo) | 5 min 51 s |
| Cold debug build | (not measured) | ~4.5 min |
| One change in the page | Vite hot reload, instant | 18 s debug, 1 min 36 s release |

Side by side, Tauri on the left: `docs/compare-light.png`, `docs/compare-dark.png`.

Known gaps in the prototype: the UI font is Segoe UI (GPUI reads TTF/OTF, the project only has Geist as woff2);
the editor's rows are 18 px instead of 20 px; the error line's number is not red (the status line says it); the
theme choice is not saved; the tool picker has no filter field or arrow keys. `gpui-pre` needs Rust 1.100,
pinned in `rust-toolchain.toml`.

## Search page (stage 1)

Ported: the modes, the text options, the folders (toggle, add with the system dialog, remove, count per folder),
results streamed every 50 ms in a variable-height list, the preview centred on the line with the matches tinted,
the file sheet for binaries, "Ir para o arquivo" with every opener and "Copiar caminho", arrows / Page Up / Page
Down / Enter / Ctrl+L, and the mode, options, folders and text kept between runs. With a search open the window
uses ~85 MB private memory.

Side by side, Tauri on the left (it searches only Projects, the native one all five default folders in the light
pair): `docs/search-compare-light.png`, `docs/search-compare-dark.png`.

Not yet (stage 2): recent searches and favorites, suggestions and ghost text, the include / exclude filter, Find in
the preview (Ctrl+F), the split handle, syntax colors and scrollbars in the preview, the shortcuts help.
