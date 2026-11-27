# Filter query syntax

One syntax for every tool, through `bs_tui_common::query`. `testdata/query.tsv` is the conformance table. A port
to another language runs the same table. Change the table first, then the
parser.

## Terms

| Input | Meaning |
|---|---|
| `foo` | Word. A regex if it is a valid regex, else literal text (`C++`, `foo(`). |
| `"a b"` | Literal text. `\"` and `\\` are escapes. |
| `'a b'` | Literal text. A `'` with no closing `'` makes the word literal (fzf `'foo`). |
| `/re/` | Regex, can contain spaces. `\/` is a `/`. The closing `/` must end the term. |
| `^foo`, `foo$` | Regex anchors (a word is a regex). |
| `name:value` | Field filter. Only for names the tool declares. Other `x:y` is a word. The value is a word, `"literal"` or `/regex/`. An empty value matches all. |

Case: smart case per term. A term with an uppercase letter is case-sensitive.
Without one, it ignores case.

## Operators

From the loosest to the tightest binding:

| Input | Meaning |
|---|---|
| `a OR b` | Either. |
| `a b`, `a AND b` | Both. |
| `a \| b` | Either. Binds tighter than a space (fzf): `a b \| c` is `a AND (b OR c)`. |
| `-a`, `!a`, `NOT a` | Not. `-` and `!` must touch the term. |
| `( … )` | Group. `(` starts a group only at the start of a term: `foo(` is a word. |

Keywords are uppercase only. Lowercase `and`, `or` and `not` are words.

## What a term matches

What you see is what matches. These rules hold for the `/` filter and for the
`\` search, in every tool.

1. A text term matches the row as it is drawn: the same characters, after the
   tool has shortened, trimmed or expanded them. A tool does not match a
   different form of the row (the raw line, the full ID, the message without
   its time).
2. A row with several cells (table columns, a title and a path) matches when
   a term matches one cell. `^` and `$` anchor to the start and end of that
   cell.
3. A row that wraps on screen matches as one text. `^` and `$` anchor to the
   start and end of the whole row.
4. A field term (`name:value`) matches the tool's data for that field. When
   the row draws that data, the matched part is highlighted too.
5. The highlight comes from the same filter and the same text that decided
   the match. Every match of a term that is not under a NOT is `matched`, in
   every pane that draws the row. A row that the filter shows has a highlight,
   unless it matched only through a NOT, through a field whose data the
   row does not draw, or through a row above it (rule 7).
6. The `\` search counts a row as a match by rule 1 to 3, and it highlights it
   by rule 5. `n` and `N` move between the rows it counts.
7. In a tree (rows under a parent row, such as agents under a session), a
   row also matches through the cells of every row above it. A term on a
   parent row keeps or drops the whole subtree: `word`
   shows the parent with all its rows, `-word` hides them all. The highlight
   is on the row that draws the matched text. A parent row shows while one of
   its rows shows. The `\` search does not use this rule: it counts only the
   row's own cells.

## Lenient parsing

Filters run as you type. The parser accepts partial input:

- An open `(` or `"` closes at the end of the input.
- A trailing operator (`foo OR`, `foo -`) is dropped.
- A stray `)` is dropped. `()` matches all.

The only error is an invalid `/regex/`.

## Exceptions

- qf: the `auto_uppercase` setting (on by default) turns a typed lowercase
  `and`, `or` or `not` into the operator when you type the space after it.
- qf: it matches file lines as they are on disk (indent and tabs kept), then
  maps the match ranges onto the drawn text, so every match is highlighted.
- qf: a text term matches the code line only, never the path that the row
  draws. Use `path:` for the path (rule 4 highlights it).
- qf: an unquoted `path:` value with `*`, `?`, `[` or `{` is a glob
  (`path:*.rs`). A quoted value is literal text.
- qf: the opt-in regex mode (`:mode regex`) reads the whole input as one
  regex, without this syntax.
