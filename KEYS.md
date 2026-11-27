# Keys

One keymap for every tool, through the `bs_tui_common` modules `keys`,
`input`, `filter`, `list`, `help`, `menu`, `picker`, `cmdline` and `complete`.

## Every screen

| Key | Action |
|---|---|
| `?`, `F1` | Help: every key of the tool. While typing, `?` is a letter, so only `F1` opens it. `?`, `F1`, `Esc` or `q` closes it. |
| `/` | Filter as you type (`QUERY.md`). `Esc` stops typing and keeps the text; `Esc` again clears it. In a list, `Enter` opens the selected row, also while typing. In a pager, `Enter` stops typing. |
| `\` `n` `N` | Search a log or pager: highlight matches without hiding lines, next / previous. |
| `Ctrl-L` | Clear the filter and the `\` search in one step, from any mode, and start typing in the filter box. Also while typing. |
| `Esc` | Cancel or clear, one step: close a popup, clear the search, clear the filter, go back one screen. **Never quits.** |
| `q` | Back out: close the current popup or screen. On the top screen, quit. In text input, `q` is a letter. |
| `Ctrl-C` | Quit, from any mode. |

## Lists

| Key | Action |
|---|---|
| `j` `k` `↓` `↑` | Next / previous row |
| `g` `G` `Home` `End` | First / last row |
| `Ctrl-D` `Ctrl-U` | Half a page down / up |
| `Ctrl-F` `Ctrl-B` `PgDn` `PgUp` | A page down / up |
| `Enter` | Open |
| `Tab` `Shift-Tab` | Mark or unmark the selected row, then move down / up (lists that act on more than one row). `Enter` acts on the marked rows, or on the selected row when none is marked. |

## A preview or log next to a list

The list keeps `j`/`k`. These keys scroll the other pane:

| Key | Action |
|---|---|
| `Ctrl-E` `Ctrl-Y` | One line down / up |
| `Shift-↓` `Shift-↑` | One line down / up |

## Two panes with rows

A screen with a list and a second pane that also has rows (a conversation, a
set of jobs) gives that pane focus.

| Key | Action |
|---|---|
| `Tab` | Move focus to the other pane, also while typing. In a screen with no row marking only. A popup, menu or `:` line takes `Tab` first. |
| `l` `→` | Focus the right pane (the pane with rows) |
| `h` `←` | Focus the list again |
| `Esc` | In the right pane: focus the list again, one step back. Never quits. |

- In the focused pane the "Lists" keys apply unchanged: `j` `k` `↓` `↑`,
  `g` `G` `Home` `End`, `Ctrl-D` `Ctrl-U`, `Ctrl-F` `Ctrl-B` `PgDn` `PgUp`,
  `Enter`.
- The preview keys (`Ctrl-E` `Ctrl-Y`, `Shift-↓` `Shift-↑`) scroll the pane
  below or beside the focused rows, as before.
- While typing, `h` `l` `←` `→` belong to the text. `Tab` still moves focus,
  and `↑` `↓` `Ctrl-J` `Ctrl-K` move the selection of the focused pane. Typed
  text still goes to the filter.
- A click focuses the pane under it and selects the row there. The wheel moves
  the selection of the pane under it.

## A pager (a log with nothing to select)

The list keys scroll the text. `G` also follows new lines. `Space` is a page down.

## Text input

readline keys, in every text box (filter, search, picker, form field):

| Key | Action |
|---|---|
| `←` `→`, `Ctrl-B` `Ctrl-F` | Cursor left / right |
| `Home` `End`, `Ctrl-A` `Ctrl-E` | Start / end of the text |
| `Backspace`, `Ctrl-H` | Delete the character before the cursor |
| `Delete` | Delete the character under the cursor |
| `Ctrl-W` | Delete the word before the cursor |
| `Ctrl-U` | Delete to the start of the text |

`Ctrl-J` `Ctrl-K` move the selection, as in fzf. They do not edit text.

## Typing and actions

Every tool opens on its list with typing on. Type at once to filter or
search the list. `↑` `↓` (and `Ctrl-J` `Ctrl-K`) move the selection while you
type, and `Enter` opens the selected row. `Esc` stops typing and keeps the
text. Then single letters act on the selected row, and `/` starts typing
again.

- `Esc` while typing never throws the text away. It stops typing and keeps it.
  In a list, `Esc` clears the filter, one step.
- Every action that has a letter should also have a `Ctrl` key that works
  while typing (the menu is `o` and `Ctrl-O`).

## Menus and pickers

`bs_tui_common::menu`: a centered popup of actions that take you somewhere else
(annals `o` / `Ctrl-O`, qf `Ctrl-O`). The completion popup (see "Completion")
stays inline.

A menu is a centered popup of actions on the selected row. `j` `k`
`↑` `↓` `Ctrl-J` `Ctrl-K` move, `Enter` or an item's own letter runs it, `Esc` or `q` closes.
Item letters must not be `j`, `k` or `q`.

`bs_tui_common::picker`: a centered popup that picks one value from a list
(a branch, a choice). It opens with typing on, and the text filters the list
with the query syntax. `↑` `↓` `Ctrl-J` `Ctrl-K` move, `Enter` picks. `Esc`
stops typing; then `j` `k` move and `Esc` or `q` closes.

## Command line

`bs_tui_common::cmdline`: `:command args`, as in vim, but without vim editing.

- `:` opens it when typing is off, or when the filter or search text is
  empty. With text in the box, `:` is a letter. A form field or a time
  prompt keeps `:` as a letter.
- It replaces the status bar with `:text█` (`LOOK.md`).
- The readline keys (`Text input`) edit it. `Enter` runs the command. `Esc`
  closes it and keeps the text for the next `:`. `Backspace` in an empty line
  closes it.
- A unique prefix of a command name runs that command. An unknown or ambiguous
  command, or a bad argument, shows an error notice.
- Commands in every tool: `:q` (`:quit`), `:help`, `:theme dark|light`. All
  other commands belong to one tool. Under `NO_COLOR`, `:theme` shows the
  error `colors are off (NO_COLOR)`.

## Completion

`bs_tui_common::complete`: one inline popup completes the word under the
cursor, in the `:` command line (command names and arguments) and in the `/`
filter (field names such as `status:`, their values, and `AND` `OR` `NOT`).
In the `:` line it opens at once and follows what you type. In the filter
it opens after you type `:` (the values of a field such as `status:`), or on
`Ctrl-Space` (field names, values, operators), when there are candidates.
While it is open it follows the word; a space or a cursor move closes it. So
plain typing never opens it, and `Enter` and the arrows stay with the list.

| Key | Action |
|---|---|
| `↓` `↑`, `Ctrl-J` `Ctrl-K` | Move the way the key points on the screen. Above the text, `↑` is the next item. |
| `Ctrl-N` `Ctrl-P` | Next / previous item, as in vim |
| `Tab`, `Enter` | Accept the selected item |
| `Esc` | Close the popup and keep the text |

The popup takes these keys only while it is open. With the popup closed, they
do what the tables above say. `Shift-↓` `Shift-↑` are not popup keys: they
still scroll a preview.

Accepting a field name shows its values. Accepting a value or an operator
adds a space and closes the popup. A value that is not one plain word is
quoted (`title:"deploy alpha"`). `Enter` on an item that equals the typed
word closes the popup and does what `Enter` does without it (open the row).
In the `:` line, `Enter` on an argument runs the command, and `Enter` in an
empty line closes it.

## Tool keys

Use lowercase letters for actions of one tool (`r` refresh, `o` open in a
browser, `y` copy). Do not take a key from the tables above.

## Known exceptions

- qf: in insert mode, `Backspace` in an empty pair (`(|)`, `"|"`) deletes
  both characters, because qf types the closing character for you.
- qf: at an empty prompt, `?` opens help, also in insert mode (as in Claude
  Code). With text in the prompt it is a letter.
- Letter actions with no `Ctrl` key while typing, because the `Ctrl` key
  edits text or scrolls (`Text input`, `Lists`): cloudtail `y` `v` `w` `f` `m`
  `e` `E` `[` `]` `a` (range-analysis prompt) `i` (analysis screen; `Ctrl-I` is `Tab`); actionator `f`; qf `zh` `zl`. Press `Esc` first,
  then the letter.
- qf: insert mode types text, so movement there is `Ctrl-J`/`Ctrl-K` and the
  arrows (fzf). Normal mode follows vim (`gg`).
- annals: `Ctrl-P` opens the provider picker (the `provider:` filter term). An open completion popup takes `Ctrl-P` first (next item).
- cloudtail: `Space`, `b`, `d`, `u` also scroll (less).
- cloudtail: `i` or `:insights` opens the logwatch analysis screen. `q` and `Esc` return to the log (the screen is a
  view over the log, not a list: `Esc` backs out here, and `Ctrl-C` still quits).
- cloudtail and logwatch analysis view: `Esc` does not focus the list. It closes the popup, then stops typing, then
  clears the filter, then clears the selection to the resting Overview; at the Overview cloudtail goes back to the
  log (logwatch stays).
- cloudtail and logwatch analysis view: `x` (and the `o` menu item) mutes or unmutes the selected pattern, with
  typing off. `Ctrl-O` opens the menu while typing. A muted pattern makes no findings and no Claude jobs.
- cloudtail analysis view: `Enter` on a pattern closes the screen and filters the log with a regex built from the
  pattern. In logwatch `Enter` keeps its own action.
- cloudtail and logwatch analysis view: `b` (and the `o` menu item, and `:alert on|off`) turns the alert for a new error
  on or off for the run. The alert is a bell plus a terminal notification. The `o` menu works with no pattern selected
  for this item.
- cloudtail and logwatch analysis view: `t` (and the `o` menu item, and `:status on|off`) shows or hides the `STAT`
  status rows in the Events pane. They are hidden at the start (`--show-status` starts them shown) but still kept, so
  showing them also shows past ones. A `kind:status` filter shows them whatever the switch says. The switch works only
  with typing off. Plain and JSON output are not changed.
- cloudtail and logwatch analysis view: `:ask <question>` asks Claude a free question about the stream.
- cloudtail and logwatch analysis view: `:mark <text>` (for example `:mark deploy v1.2`) records a marker at the
  current stream time. It works with Claude off. The text loses control characters and is cut to 80 characters. The
  session keeps the newest 50 markers.
- cloudtail and logwatch analysis view: `:save [name]` writes a snapshot of the view (patterns, events, usage, markers)
  to the state folder (`snapshots/`, file mode 0600, raw examples, no redaction). In a snapshot opened with
  `logwatch --load` the view is read-only: explain, `x`, `:ask`, `:mark` and `:save` show `snapshot is read-only`.
- wtclean: `a` marks every visible worktree, or unmarks them when all are marked. It has no `Ctrl` twin, because
  `Ctrl-A` moves to the start of the text. `Esc` with no filter clears the marks. `Enter` opens a delete question
  (`y` all, `s` skip dirty, `b` also delete branches, `n` `Esc` `q` cancel). `d` deletes the marked or selected
  worktrees at once and asks only when one is dirty or locked; it has no `Ctrl` twin, because `Ctrl-D` is half a
  page.
- actionator run view: `j`/`k` select the job; `g`/`G` and the paging keys
  scroll the log (a pager).
