<p align="center">
  <img src=".github/assets/banner.png" alt="bs-tui-common" width="640">
</p>

# bs-tui-common

Shared filter syntax, keys, and look for [ratatui](https://ratatui.rs) TUIs.

The Better Slop terminal tools all use this crate. It gives them the same
filter box, the same keys and the same colors. What you learn in one tool also
works in the others.

```toml
[dependencies]
bs-tui-common = { git = "https://github.com/betterslop/bs-tui-common" }
```

## Example

```rust
use bs_tui_common::query::Filter;

let rows = ["fix the parser", "parser docs", "add tests"];

// `None` when the query is empty: every row matches.
let filter = Filter::new("parser -docs", &[], true)?;
let hits: Vec<&str> = rows
    .into_iter()
    .filter(|row| filter.as_ref().is_none_or(|f| f.is_match(*row)))
    .collect();

assert_eq!(hits, ["fix the parser"]);
```

## Modules

- `query`, `filter`, `search`, `highlight`: Lucene-style filters with fzf shorthands (`!`, `|`), the `/` filter box, the `\` search with `n`/`N`, and matched text. Spec: [QUERY.md](QUERY.md).
- `keys`, `input`, `list`, `help`, `menu`, `picker`, `cmdline`, `complete`: vim movement, the readline text box, selection and mouse helpers, the `?` popup, action menus, the pick-one popup, the `:` command line, the inline completion popup. Spec: [KEYS.md](KEYS.md).
- `theme`, `frame`, `notice`, `icons`, `rows`, `layout`: palettes for dark, light and `NO_COLOR`, the title and status bars, panes and popups, notices, status icons and the spinner, multi-line rows, the narrow-screen width. Spec: [LOOK.md](LOOK.md).
- `term`: terminal setup and teardown, the panic hook, and `term::main` for `error: …` and exit codes.
- `paths`, `open`, `clipboard`: XDG folders, a browser or app started without output, copy with OSC 52.

`term::init()` picks the palette first. It asks the terminal for its
background, and a late reply arrives as key presses. A tool with its own theme
setting calls `theme::init_with()` before it.

## Tests

`cargo test` runs [testdata/query.tsv](testdata/query.tsv), the conformance
table for the query syntax. A port to another language can run the same table.

## License

[MIT](LICENSE)

<br>
<br>

<table align="center">
  <tr>
    <td valign="middle"><a href="https://github.com/betterslop"><img src=".github/assets/betterslop.png" alt="Better Slop Industries" width="60" align="left"></a></td>
    <td valign="middle"><small>Another quality project from <a href="https://github.com/betterslop">Better Slop Industries</a><br>
    See our other work on <a href="https://github.com/betterslop">GitHub</a></small></td>
  </tr>
</table>
