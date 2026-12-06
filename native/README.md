# Toolbox native (GPUI prototype)

A prototype of Toolbox in 100% Rust with GPUI, to decide whether to convert the Tauri app. The Debugger, Search and
JSON pages are ported (the Debugger in part). The Tauri app (`src/`, `src-tauri/`) is untouched and still the real app.

```bash
cargo run              # the window: Debugger first, the tool picker or Ctrl+1 / Ctrl+2 / Ctrl+3 to switch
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

## Search page

Ported: the modes, the text options, the folders (toggle, add with the system dialog, remove, count per folder),
results streamed every 50 ms in a variable-height list, the preview centred on the line with the matches tinted,
the file sheet for binaries, "Ir para o arquivo" with every opener and "Copiar caminho", arrows / Page Up / Page
Down / Enter / Ctrl+L, and the mode, options, folders and text kept between runs. With a search open the window
uses ~85 MB private memory.

Side by side, Tauri on the left (it searches only Projects, the native one all five default folders in the light
pair): `docs/search-compare-light.png`, `docs/search-compare-dark.png`.

Stage 2 adds: syntax colors in the preview (syntect's TextMate grammars from `two-face`, mapped onto the web UI's
GitHub colors, up to 15 000 lines), scrollbars, the split handle (35 % by default as on the web, drag or ←/→ when
focused, kept between runs), Find in the preview (Ctrl+F, Enter / Shift+Enter, Esc), the include / exclude filter
with its chip, recent searches and favorites (the start screen, the star in the preview header), the history list
(↓ in the empty field, pin, remove, clear, Ctrl+Enter opens a favorite), the ghost of a recent search (Tab or → at
the end), and the shortcuts help.

Known gaps: the colors come from TextMate grammars, not tree-sitter, so a few tokens differ from the web (constants
such as `MAX_NAME_RESULTS` are not blue); the ghost is laid over the field at a measured offset, since
gpui-component's single-line input has no ghost text; the history icon is Lucide's `rotate-ccw-clock` (the icon set
has no `history`); the shortcuts help has no Ctrl+K row, there is no command palette yet; the go-to-file menu opens a
few pixels closer than 8 px. All of it was driven through window messages, never the real cursor or keyboard.

## Debugger page

Stage 1. It reuses `src-tauri/src/debugger.rs` (the browser link) through `toolbox-core`, which is why
native now depends on `tungstenite`, the same crate src-tauri uses. Ported: connecting to a dedicated or the main
profile of Edge or Chrome, the target menu (tabs, refresh, disconnect), the file list (folders, filter, internal
files folded, collapsed folders kept), source maps (inline or fetched in the page), the code with syntax colors,
tabs (preview, pin, back / forward, close), breakpoints placed on the original line (kept between runs, moved to the
next line with code, toggled on or off with Shift+click), the paused line, resume / pause / step over / into / out
by original line (F5, F10, F11, Shift+F11) with `node_modules` blackboxed, and the shortcuts help.

Part 2 adds the debug column: the watched expressions first (kept between runs, evaluated on every pause and frame
change without side effects, added through the "+" of their heading, Enter adds, Escape cancels), then the call
stack (library frames folded, a click selects the frame, opens its line and loads its scopes) and the scopes'
variables opened level by level. Sections fold, and stay folded between runs. The run status sits in a pill, green
while running and yellow while paused, set off from the run controls by a separator; unlike the web UI, which lists
the stack first and always shows the watch field.

The breakpoint list sits at the foot of the column: grouped by file with the line's text, a box turns each on or
off, a click opens its line, the right-click menu sets a condition or a logpoint (written in place, Enter or leaving
the field keeps it, Escape drops it), the header deactivates them all (also Ctrl+F8) or removes them all after a
second click.

Stage 2 starts with editing values: the pencil beside a variable or property (local, closure and catch scopes, and
any object's properties) opens a field where an expression is evaluated in the paused frame. Enter applies it, a
failure shows the browser's message and keeps the field, Escape or leaving the field drops it. A `const` keeps its
value, as in the browser.

The side column has tabs, Depuração and Logs (kept between runs, pausing brings Depuração forward). Logs shows the
page's console and the browser's own messages: formatted like the browser's (`%s`, `%d`, `%o`, `%c`, object and array
previews), errors and warnings tinted, filtered by text and by level, the newest 2000 kept, followed at the end until
scrolled up, cleared on reload. A message's place opens its original line. The command line runs JavaScript in the
page, or in the paused frame with its variables, and the arrows walk back through what was run. The tab counts the
errors.

While paused in the file shown, resting the pointer on a name for 150 ms shows its value in a card above the line:
the chain up to the word (`user.profile?.name`, not a member of a call), evaluated in the selected frame without side
effects. Its objects open like the variables', the card stays while the pointer is on it and opens closed the next
time.

Ctrl+P opens a file by name: the files visited last come first, then the project's own by path, and typed letters
match in order, a run of them or the starts of words first, a match in the name before one in the folders, a
dependency's file after the project's. Arrows move, Enter or a click opens, Escape closes. A click anywhere on the page
gives it the keys, so its shortcuts work without a field focused.

The files column has two tabs, Arquivos and Buscar (kept between runs). Ctrl+F selects the name filter, Ctrl+Shift+F
the code search: every loaded file but the dependencies, with case, whole word and regex toggles and the include and
exclude globs of the Search page, searched 425 ms after the last key. Results come grouped by file, up to 150 lines,
each file collapsible; a click opens the line, Enter the first result. The query, toggles and globs are kept.

The Rede tab lists the page's calls, up to 1000, newest at the bottom: Fetch/XHR by default or every type, the
Toolbox's own source-map fetches hidden unless asked, filtered by URL and by status (Todas, Falhas, 4xx, 5xx), with
the failures counted on the tab. A reload clears the list unless "Manter ao recarregar" is on (kept between runs). A
call opens its detail: method and URL, status, time, size and type, the posted and response bodies (JSON pretty-printed
and colored, copyable) and both header lists; the arrows, or up and down, move to the next call. The "…" menu exports
the calls shown as a HAR file, with the response bodies the browser still has, and slows the network (4G, 3G rápido,
3G lento, Sem conexão) until the app is closed; while slowed, the button shows the speed. In the detail, Refazer
sends the call again through the page, with its headers and cookies (a posted body opens in an editor first), and
opens the new call, marked "refeita"; the copy button copies it as cURL (bash), its menu as cURL (cmd), PowerShell,
fetch, the URL or the response. A right click on a row offers the same copies. "Buscar também nos corpos", in the
type menu, makes the filter look in the posted bodies and in the responses too, read from the browser 100 at a time
and kept for the HAR export.

The Simulações tab answers the page's calls with made-up responses. A rule takes every call whose URL contains a
piece of text, on any site, with one method or all, and answers with a status, headers and a JSON body, after a delay
if asked; the first rule that is on wins, and a rule an earlier one hides says so. "Simular resposta", on a call's
right click, starts a rule from it (its path, method, status, type and body). The editor lists the recent calls the
rule takes, with the piece marked, and can copy the last real response into the body. Rules can be turned off one by
one or all at once, duplicated and removed; they are kept between runs with their answer counts, and the calls they
answered show "simulada" in the Rede tab.

A rule's body can also be JavaScript, run in the app by QuickJS (`rquickjs`), never in the page: the code gets the
request and, with "Chamar a API real", the real response, which it changes before the page sees it (the call is
paused at the response stage). What it returns becomes the body, as JSON unless it is text. A script that fails
answers 500 with its error, which the rule's row and editor show; "Testar com a última chamada" runs it on a call the
page already made. Scripts stop after 2 seconds and have no `URL`, `fetch` or timers. The "…" menu by "Nova regra"
exports the rules to a JSON file and imports them back, in the web UI's format, so rules move between both apps;
imported rules get new ids and go after the ones kept. A rule moves by the grip on its left, dragged onto another
rule or with Alt+↑/↓ once the grip was pressed, since the first rule that matches answers. A JSON body's broken line
is tinted in the editor; a script's function line and closing brace sit inside its field but cannot be edited.

Stage 4 (Editar) starts with the project folder: "Pasta do projeto" by the tab picks where the page's files live on
disk, kept per origin. With a folder set, Ctrl+P also lists the folder's files by name (a disk icon marks the ones the
page has not loaded), and one picked opens from disk until the page loads its own copy; a file that is not text opens
in its own app. Search in code (Ctrl+Shift+F) adds the folder's files the page has not loaded, marked with the same
disk icon, and a hit in one opens it from disk at its line.

Files the page loaded can be edited. The lock in the code header opens the whole file in an editor at the last line
clicked; Ctrl+Enter applies, Escape leaves without applying. The browser no longer swaps a running script's code, so
the edit is served in place of the script on the next load ("Recarregar para aplicar" in the toolbar), through
`Fetch` at the response stage, alongside the mocks, and only while the server still sends the file the edit was made
on. Lines the compiler rewrote (imports, types, JSX) refuse the edit, named by their numbers. Edited lines are marked
in the gutter, and the header counts them, undoes them all, copies the file and opens it from the project folder in
its own app. A right click on an edited line undoes that edit. The "Editados" panel beside the files lists every
edited file, with its undo and one for all, each confirmed in place. Edits are kept per page origin in
`%LOCALAPPDATA%\Toolbox\debugger-edits`, in the web UI's format, and served again in the next session; "Edições
locais" in the toolbar turns them off (the page runs its own files and nothing can be edited) and on again.

Known gaps: no double click to edit; a function's value starts with its source instead of empty; mock scripts' closing brace sits at the bottom of the field rather than right
after the code; the network tab's slowed button
is gray, not the web's blue tint; the logs' and network filter fields run on every key instead of after a pause; no column handles or side panels; search in code's lines are not syntax colored; lines an edit adds show on its last row, joined by spaces, since the code view's rows share one height; the code's right click menu has only the undo, not the web's breakpoint rule items; the edit notifications have no
reload button, the toolbar's is the way; Ctrl+P folds case but not accents, and filters on every key; open tabs are not kept between runs; pausing brings the window to the front, as the web UI does. Edge 158
on this machine quits at once when started with `--remote-debugging-pipe`, so the dedicated Edge profile does not
connect, in the Tauri app too; Chrome works. Shift+click, Ctrl+W and Alt+arrows were not driven in the window.
