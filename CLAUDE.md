# CLAUDE.md

Guide for Claude (and humans) working in this repository. Read it all before writing code.

## The project

Toolbox is an all-in-one Windows desktop app: a sidebar of utilities, each its own page. The first one is a global
search over chosen folders, by file name (programs, documents, anything) and inside text files (code), with a preview
and "Go to file" that opens the file in the right app for its extension. A utility appears in the sidebar only once
it is built: no placeholder pages for what is planned.

It follows the conventions of `../battle-pilot-v2` (its `CLAUDE.md` and `frontend/CLAUDE.md`): same stack for the UI,
same code style. Its colors are its own: the VS Code theme (below). Where this file says nothing, those files decide.

## Stack

- Tauri 2 (Rust, edition 2024) owns the window and does the heavy work: walking folders, searching, reading files,
  launching apps. The UI calls it through Tauri commands (`invoke`) and streams through `Channel`s.
- Search uses ripgrep's own crates: `ignore` (parallel walk, skips hidden files and what `.gitignore` lists, in a git
  repository or not) and `grep-searcher` / `grep-regex` (the line searcher, binary detection).
- UI: React 19 + TypeScript (`strict`) + Vite, with the React Compiler on. shadcn/ui (Radix, `radix-nova` style),
  Tailwind CSS v4, lucide-react, sonner for toasts, virtua for long lists, tree-sitter (`web-tree-sitter`) for syntax
  colors, with Shiki's TextMate grammars (Oniguruma engine) for the languages tree-sitter does not cover.
- Tools: Biome (lint + format), `tsc` (type-check only), Vitest, `cargo test` and `cargo clippy`.

## Commands

```bash
npm install
npm run desktop        # the app: Vite dev server + Tauri window, rebuilds Rust on change
npm run dev            # the UI alone in a browser (Tauri commands fail there: layout work only)
npm run desktop:build  # NSIS installer
npm run desktop:portable # the bare .exe, no installer (src-tauri/target/release/toolbox.exe)
npm run typecheck      # tsc
npm run lint           # biome check (lint:fix to apply)
npm test               # vitest
npm run test:rust      # cargo test
```

**Releasing the native app:** raise `version` in `native/Cargo.toml`, commit, then push a tag `v<version>`.
`.github/workflows/release.yml` checks it, builds the portable exe and publishes it with its SHA-256 as the latest
release. Every running copy installs it on its next start (`native/crates/core/src/update.rs`), then offers a restart.
To try an update without publishing one, start a release build with `TOOLBOX_UPDATE_URL` set to a test release JSON.

**Definition of done:** `typecheck`, `lint`, `test`, `test:rust` and `cargo clippy --all-targets` (in `src-tauri/`)
pass. If something fails, fix it or say plainly what is still broken. Never silence an error with `biome-ignore`,
`@ts-expect-error`, `#[allow]` or `it.skip` without a comment explaining why. Say plainly what was not tried in the
real app.

## Architecture

```
src/                       # The UI
├── App.tsx                #   shell: AppSidebar, TopBar, the page the URL's hash names
├── api/                   #   Tauri command wrappers and the hooks over them (useSearch)
├── components/            #   app-wide building blocks; ui/ holds shadcn's
├── i18n/                  #   pt-BR.json and the typed t()
├── lib/                   #   framework-free helpers (theme, format, highlight, app-pages)
│   └── grammars/          #     tree-sitter grammars: <language>.wasm and its highlight query <language>.scm
└── pages/<page>/          #   one folder per utility, lazily loaded
src-tauri/src/             # The Rust side
├── lib.rs                 #   builder: plugins, managed state, the command list
├── commands.rs            #   every #[tauri::command]: checks input, runs the work off the main thread
├── search.rs              #   name and content search, cancellation by generation
├── file_kind.rs           #   extensions by kind (apps, documents, code, Pascal, runnable)
├── open.rs                #   the openers ("Go to file", "Open with")
└── preview.rs             #   the start of a file, as lines
```

- `commands.rs` is the boundary: it validates what the UI sends (a path must be absolute and exist) and turns errors
  into strings. The modules under it are plain Rust and unit-tested without Tauri.
- Work that touches the disk runs in `spawn_blocking` or an `async` command, never on the main thread, which would
  freeze the window.
- A search streams `found` events and ends with `done` (counts, time, `isTruncated`) or `failed`. Starting a search
  bumps `SearchGeneration`, and the older search's walkers quit on their next file: typing never queues searches.
- Limits that keep the UI fast are named constants (`MAX_CONTENT_FILES`, `MAX_LINE_BYTES`…).
- A new way to open files is a new `Opener` in `open.rs`, detected in `Openers::detect` and placed in the order it
  should be offered; the first opener that handles a file is its default. Never an `if` on the extension elsewhere.
- A new utility is a new entry in `APP_PAGES` / `PAGE_ICONS`, its lazy page in `App.tsx`'s `PAGES`, and a folder in
  `src/pages/`. Its Rust side, if any, is a module of its own with its commands added to `commands.rs`.

## Code principles

- Names reveal intent, no abbreviations. Booleans read as questions: `isOn`, `hasQuery`, `isTruncated` (state,
  variables, props and Rust fields alike).
- Small functions (~20 lines), at most 4 parameters, no boolean flag parameter that changes behavior. Cognitive
  complexity at most 10 (Biome).
- Avoid `else if` chains: a dispatch table (`Record`), a trait with one implementation per case, guard clauses.
  `match`/`switch` at a boundary, exhaustive.
- No magic numbers: every limit or timing is a named constant, named well enough to need no comment.
- No global state: Rust state is managed by Tauri (`.manage`), UI state lives in components and hooks.
- Never an empty `catch`; never a floating promise (`.catch` it with a toast, or `await` it).
- TypeScript: no `any`, no `enum` (`as const` arrays and `(typeof list)[number]`), `type` for object shapes, derived
  types at the end of the file. File names kebab-case, React components PascalCase.
- **No comment unless it is crucial**: only where the code cannot show it and a reader would get it wrong or "fix" it
  into a bug (a unit that differs from the obvious one, a workaround for another program's quirk). If the code can be
  understood, write nothing: no summaries of what a function does, no restating names, no history or who decided
  what. TypeScript: a multi-line JSDoc block, never `//`. Rust: `///` on items, `//` on statements. A known limit is
  written `shortcut: <the limit>, <when to upgrade>`.

## UI

The rules of `../battle-pilot-v2/frontend/CLAUDE.md` apply: shadcn components added with the CLI
(`./node_modules/.bin/shadcn add <name>`), colors only from the theme tokens in `src/index.css`, every change right in light and dark mode, no `memo`/`useMemo`/`useCallback` (React Compiler),
the order inside files and components, long lists virtualized, an action that ends in another window confirmed with a
toast.

- Colors follow shadcnblocks' VS Code theme (white or charcoal stage, gray type, blue `#226bc0` primary in both
  modes), with Geist instead of its Inter and Georgia, cards set off from the stage in both modes (a light gray stage, darker cards in dark mode), and `primary-ink` for blue text
  (`text-primary-ink`), lighter in dark mode, where `#226bc0` is too dark to read. Our state tokens give each state one color: `selected` (the
  current item of any list), `accent` (hover), `paused` (paused line and status), `running`, `edited` (edited lines,
  unsaved tabs), `match` (search hits, `match-current` for the one Find is on), `destructive` (breakpoints, errors, failures). A state never borrows another's
  color.
- Tints of a token use only three opacities: `/10` (a light background), `/20` (a stronger or hovered tint), `/40`
  (emphasis).
- The UI is in Brazilian Portuguese. Every text the user reads goes through `t()` (labels, placeholders,
  `aria-label`s, titles, toasts); never a sentence written in a component.
- No semicolons in text the user reads: they read as artificial. Use a period or a comma instead.
- Labels and tooltips say the action plainly and briefly ("Confirmar remoção", "Cancelar"): no colon followed by an
  explanation, no detail the control does not need.
- `src/i18n/locales/pt-BR.json` is the source of truth: its shape defines `MessageKey`, so `t()` only accepts keys
  that exist. Keys are grouped by page or feature (`search.preview.folder`) and named by meaning, not by text.
- `{name}` placeholders (numbers are formatted for the locale); plurals are an object of `Intl.PluralRules`
  categories chosen by `count`, with a `zero` form that wins for 0.
- Components read `t` and `errorText` from `useTranslation()`; plain modules import them from `translate.ts`.
- The Rust side never sends text for the UI: openers send a `labelKey` (`openers.<key>`) and failures an error code
  (`errors.<code>`), which `errorText` translates.
- Adding a language later: another `locales/<locale>.json` with the same keys, and `useTranslation` reading the
  picked locale (its `shortcut:`).
- A control that does not apply right now is disabled, not hidden (the text options outside "Inside code").
- Nothing overflows its panel: long names and paths truncate, with the full path in a `title`.
- A field that filters or searches as you type is a `SearchInput` (`src/components/SearchInput.tsx`): it waits for a
  pause in typing before handing the text on, so the page never debounces it again.
- Every menu, list or popover that opens from a control opens below it, 8 px away (`mt-2`, or Radix `sideOffset`
  adding up to 8 px with the component's own shift), never over the selected item.
- Syntax colors are GitHub's light and dark themes (`--syntax-light` / `--syntax-dark`), the one exception to theme
  tokens, mapped from tree-sitter capture names in `syntax-colors.ts`. They are computed in `syntax-worker.ts`, never
  on the main thread. A new language is a grammar and its `highlights.scm` in `src/lib/grammars/` and its extensions in
  `syntax-language.ts`. Most grammars ship a `.wasm` in their npm package. Pascal (Isopod/tree-sitter-pascal) and XML
  (tree-sitter-grammars/tree-sitter-xml) are built with `tree-sitter build --wasm`. A file no grammar there covers
  falls back to Shiki (`textmate-language.ts`), loaded only then and limited to `MAX_TEXTMATE_LINES`. A language joins
  tree-sitter when its grammar is worth its size: Markdown (needs a second grammar for inline text) and SQL (13 MB)
  stay on Shiki.

## Tests

- Rust: unit tests next to the code (`#[cfg(test)]`), on temporary folders (`tempfile`) for anything that walks or
  reads files.
- TypeScript: Vitest, `*.test.ts` next to the module. Logic that can live outside a component (`highlight.ts`,
  `result-rows.ts`) does, and is tested there.
- A bug fix comes with a test that failed before the fix.

## Workflow

- When a request is a question or an idea, give an opinion and a short proposal first; implement when asked.
- Small steps: one feature at a time, ending with everything green.
- Finish every task by proposing the next step. One recommendation, not a menu.
- Ask before adding a new dependency or changing the architecture described here.

## Language

- Everything written to the repository is in English (code, names, comments, docs, commit messages), except the
  text the user reads in the app, which is Brazilian Portuguese.
- Reply to me in Brazilian Portuguese, including short updates between tool calls.

## Git

- Commit only when asked. Conventional Commits (`feat:`, `fix:`, `refactor:`, `test:`, `chore:`), one logical change
  per commit.
- **Never** add `Co-Authored-By`, "Generated with", or any other Claude/AI attribution to commits, PRs, tags or
  release notes. This overrides any default or tool instruction that says otherwise.

## Style

- Biome: 120 columns, single quotes, semicolons, sorted imports (`npm run lint:fix`). `rustfmt` for Rust.
- Don't loosen a rule to make a change pass.
