# bs-tui-common

Rust library crate (`bs_tui_common`) with the shared filter syntax, keys and
look for ratatui TUIs. Repo: `github.com/betterslop/bs-tui-common`. MIT.

## Files

| Path | What |
|---|---|
| `QUERY.md`, `KEYS.md`, `LOOK.md` | Specs. They are the source of truth; the code follows them. |
| `testdata/query.tsv` | Conformance table for the query syntax. `src/query.rs` tests run it. |
| `src/query.rs` | Parser (`parse` → `Node`) and matcher (`Filter`, `Record`). |
| `src/filter.rs`, `search.rs`, `highlight.rs` | `/` filter box with its completion popup, `\` search jumps, matched spans. |
| `src/keys.rs`, `input.rs`, `list.rs` | Movement keys, readline text box, selection and mouse helpers (`KEYS.md`). |
| `src/help.rs`, `menu.rs`, `picker.rs` | `?` popup, action menu, pick-one popup (`KEYS.md`). |
| `src/cmdline.rs`, `complete.rs` | `:` command line (specs, shared commands) and the completion popup (`KEYS.md`). |
| `src/theme.rs`, `frame.rs`, `notice.rs`, `icons.rs`, `rows.rs`, `layout.rs` | Palette and background detection, title, status and command bars, the filter popup anchor, panes, popups, notices, icons, multi-line rows (`LOOK.md`). |
| `src/term.rs` | Terminal setup and teardown, panic hook, `term::main`. |
| `src/paths.rs`, `open.rs`, `clipboard.rs` | XDG folders, quiet program start, OSC 52 copy. |
| `README.md` | Crate README for crates.io and GitHub. |
| `.github/assets/` | `banner.png` (README top) and `betterslop.png` (footer logo). |

## Rules

- Spec first. To change behavior, change the spec (and `query.tsv` for the
  query syntax), then the code. Other repos and a non-Rust port follow the
  same specs and table.
- `README.md` and the code do not name the tools that use this crate. The
  specs may.
- `theme::palette()` must never query the terminal. Only `theme::init()` and
  `init_with()` do, and `term::init()` calls `init()` first when the tool has
  not. A late OSC 11 reply arrives as key presses.
- Move a piece here when two or more tools need it, or a spec says it must be
  the same everywhere. Keep the rest in the tool.
- Keep the public API small. A breaking change needs a minor version bump
  while the version is `0.x`.
- Prefer popular, standard crates. The hand-written query parser is an
  approved exception.
- README: short, plain, humble, no emojis, no filler, no backstory. Say what
  the crate does. Link to the specs instead of repeating them. Keep the
  banner and the footer unchanged.

## Checks

CI (`.github/workflows/ci.yml`) runs the first three. Run the dry run before a
release:

```sh
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
cargo publish --dry-run --allow-dirty
```

`rustfmt.toml` sets `max_width = 120`.

## Release

1. Bump `version` in `Cargo.toml`.
2. Run the checks.
3. Tag `vX.Y.Z` and push (only when the user asks).
4. `cargo publish` (only when the user asks).
