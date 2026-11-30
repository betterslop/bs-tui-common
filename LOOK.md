# Look

Every tool uses `bs_tui_common::theme`, through `term::init()` (or
`theme::init_with()` first, for a tool with its own theme setting).

## Frame

```
 tool  context · context                                 (title bar)
┌ Pane ───────────────┐┌ Pane ───────────────────────┐
│▌selected row        ││                             │
│ row                 ││                             │
└─────────────────────┘└─────────────────────────────┘
 /filter · hint · hint · ? help                          (status bar)
```

- Row 1 is the title bar: the tool name in `badge`, then context in `bar`.
  Context parts are separated by ` · `.
- The last row is the status bar in `bar`, in this order:
  1. A notice, if there is one (`saved`, an error), in the role of its kind.
  2. The filter: `/text█` while you type, `/text` when a filter is on. The
     search uses `\` the same way. With both on, the filter shows first. An invalid `/regex/` shows after it in
     `error`.
  3. The tool's state, if any (a spinner, counts, flags).
  4. Hints, separated by ` · `, in `dim`. The last hint is `? help`, or
     `F1 help` while typing. The help hint always shows whole: when the bar
     is too narrow, the first hints are dropped, then the last state parts.

  A notice never hides the filter: it shows at most 60 characters, then `…`.
  The next key press clears the notice.
- The `:` command line (`KEYS.md`) replaces the whole status bar while it is
  open: `:text█` in `bar`.
- Notices have four kinds: info, ok, warn, error. Each kind uses the role of
  the same name.
- Panes use plain borders in `border`, with the title padded: `┌ Runs 3/12 ┐`.
  A filtered list shows `shown/total` in its title.
- With more than one pane that has rows, the focused pane's border is
  `accent`. The other panes keep `border`.
- Popups (help, menus, pickers) are centered, with rounded borders in
  `accent`.
- The completion popup (`KEYS.md`) is not centered. It has the same border
  and sits next to the word it completes: above text at the bottom of the
  screen (the status bar), below text at the top.
  - At most 8 rows show, and at most half the screen width (at least 20
    columns). A long label loses its middle to `…`. On a short screen fewer
    rows show: the popup never covers the line it completes.
  - The first item is next to the text, so above the text the list runs
    upward.
  - The selected item has the `▌` marker in `marker` and the `selected`
    background.
  - Letters that match the typed word are `matched`.
  - When the items mix kinds (field, value, operator), a right-aligned kind
    column shows in `dim`.
  - With more items than rows, the border shows `n/total` on the side away
    from the text.
- Below 100 columns (`layout::NARROW_WIDTH`) a screen is narrow: panes stack
  vertically and tables drop their least useful columns.
- A spinner (`⠋⠙⠹…`, in `warn`) shows work the tool itself is doing, such as a
  search or a fetch. The status icons below show the state of a row.

## Roles

| Role | Dark | Light | NO_COLOR |
|---|---|---|---|
| dim | DarkGray | rgb(120,120,120) | none |
| accent | Cyan | rgb(20,90,170) | bold |
| info | Cyan | rgb(20,90,170) | none |
| ok | Green | rgb(30,120,30) | none |
| warn | Yellow | rgb(160,90,0) | bold |
| error | Red | rgb(190,20,20) | bold |
| selected | bg rgb(58,58,74), bold | bg rgb(215,222,238), bold | reverse |
| marker `▌` | Cyan | rgb(20,90,170) | none |
| matched | Black on Yellow, bold | Black on rgb(255,213,79), bold | bold underline |
| bar | 252 on 236 | 236 on 254 | reverse |
| badge | Black on Cyan, bold | rgb(255,255,255) on rgb(20,90,170), bold | bold reverse |
| border | DarkGray | rgb(175,175,175) | none |

Order of choice: `NO_COLOR`, then `TUI_THEME=dark|light`, then the tool's own
setting (a config key, if the tool has one), then the terminal background
(OSC 11, `COLORFGBG`, the macOS appearance), then dark.

## Tints

A tint tells items of one kind apart, for example the log groups in one stream
or the live sessions in one conversation. No role uses these colors, so a tint
never reads as a state. Use `theme::tint(n)`; item `n` gets tint `n % TINTS`.
Give each item a tint that stays while the item shows.

| Tint | Dark (256 colors) | Light | NO_COLOR |
|---|---|---|---|
| 0 | 69 (blue) | rgb(30,80,200) | bold |
| 1 | 141 (violet) | rgb(120,40,180) | bold |
| 2 | 213 (pink) | rgb(180,30,130) | bold |
| 3 | 209 (salmon) | rgb(120,90,40) | bold |
| 4 | 180 (tan) | rgb(0,120,120) | bold |

## Charts

Small charts use ratatui's own widgets and only theme roles. Use `Marker::HalfBlock` for a `Chart` (it draws on
every terminal, also over SSH from a phone), never Braille. A chart is at most 6 rows tall, and it shrinks or hides
before the text around it does. A chart cut by the edge of a scrolling pane shows fewer rows, then none.

| Part | Role |
|---|---|
| Error and fatal series, bars | `error` |
| Warn series, bars | `warn` |
| Other bars | `info` (info), `dim` (unknown, trace, debug) |
| Level names in a bar block | `dim` |
| Usual or baseline line (dotted) | `dim` |
| Axis lines | `border` |
| Axis labels, chart titles | `dim` |
| Gauge fill (`LineGauge`) | `accent` |
| Gauge empty part | `border` |
| Marker line (`:mark`) on a trend chart | `accent` |
| Marker label | `dim` |

- A series that mixes warn and error uses `error`.
- A trend chart has a title line that says what it counts and the unit (`Warn + error events per second`), then one
  legend line: a swatch and a number for each line. The drawn line is `━` (`error`), the usual line is dotted and its
  swatch is `┄` (`dim`). The two shapes differ, so the legend and the chart read without color. Text of the legend
  is plain.
- The y axis shows `0` and the top with its unit (`1.4/s`). The top is the larger of the series and the usual rate.
- The x axis starts at the first period that has data and ends at `now`, and its first label is the real span
  (`-6m`, up to `-59m`). Nothing is drawn before the data starts. With fewer than 2 points the chart is replaced by
  the line `collecting data…` in `dim`.
- The usual rate of a chart is the number the status line shows, not a second calculation.
- A marker (`:mark`) is a vertical line from the x axis to the top of the trend plot at its minute, with its text
  (cut to 12 characters) in `dim` beside the top of the line. Markers older than the first period of data are not
  drawn. The legend then adds `┃ mark` (`┃` in `accent`).
- A trend plot is at most 72 columns wide and sits at the left of the pane. It is 5 or 6 rows tall.
- When the trend plot does not fit (fewer than 4 rows), one line replaces it: the title, then a sparkline of the same
  series in the role of the series. The title and legend stay. No blank lines are left.
- Counts per category (levels) are a block of text, not a stretched chart: one row each with the name, the count
  (with thousands commas), the percent and a bar of at most 24 columns, aligned in columns. The bar is the share of
  the total, in the role of the level.
- A source split (pattern detail, "Sources") is the same block, with a source name in place of the level name: one row
  each with the name (cut from the front, so the end stays), the count, the percent and a bar of at most 16 columns in
  the role of the pattern's level. Rows are most events first, then an `other` row (name in `dim`) for events of
  sources that did not fit. The block is a title in `dim` after a blank line, and it is absent when nothing has a source.
- A latency fact (pattern detail, "Latency") is one fact line, `p50 12 ms · p95 340 ms · max 2.1 s`, in plain text. Under
  it, the p95 of each of the newest 10 minutes is a sparkline (the same bars as "Per minute") in `warn`, with a title in
  `dim` that says the unit and the peak. Both are absent when the pattern has no duration field.
- A field split (pattern detail, "Fields") is a title in `dim` after a blank line, then one fact line for each field: the
  field name as the label (cut to fit) and its values as `value: count (percent)` joined by ` · `, then `other: …`.
  A field of ids shows `all distinct (N events)` and no values. The block is absent when the pattern has no fields.
- A "History" fact (pattern detail, when a baseline file is in use) reads `first seen 3 days ago (2026-11-19)`,
  `first seen this run` or `first seen in an earlier run`.
- A loaded snapshot shows `SNAPSHOT` in `accent` in the title bar in place of `LIVE` or `EOF`, and the tool's title says
  `snapshot NAME · saved DATE`.
- Under `NO_COLOR`, `error`, `warn` and `accent` are bold and the rest has no style. Every chart then has its numbers
  in text (a label, a value after each bar, a percent in the gauge), and the baseline is a flat line, so the chart
  still reads without color.

## Rows

- The selected row has the `selected` background and a `▌` marker in `marker`.
  An unfocused pane keeps its selected row in the same style.
- Rows of more than one line (`bs_tui_common::rows`) end with a `─` rule in
  `border`. The `▌` marker covers the row's text lines, and the `selected`
  background stops above the rule.
- Status icons: `✓` ok, `✗` error, `●` warn (running), `○` accent (queued),
  `↷ ⊘ •` dim.
- An AI answer (an `Insight`: incident, explain, ask, status update, range summary) is structured, not one paragraph.
  It has a headline and up to 4 issues, one per independent problem, most severe first (a status update has at most
  2). Healthy or routine patterns get no issue. Its events row shows the headline (at most 90 characters), then
  ` · 2 issues` in `dim` when there is more than one issue, then ` · 5.6k tok` in `dim` when Claude was called.
  Its detail pane has, top to bottom: the headline in bold; then each issue after a blank line. An issue starts with
  its title line: the status icon of its level (`✗` `error`, `●` `warn`, `•` `dim` for info), a space, the title in bold
  (at most 80 characters) and the issue's pattern ids (`p83`) in `accent`. Under it, indented by 2 columns, come the
  sections "What happened" (at most 3 facts, at most 120 characters each), "Likely cause" (at most 2, at most 140
  characters; a cause Claude is less sure of ends with `(possible)`) and "Check next" (at most 2 steps, at most 120
  characters), each a title in `dim` and one `•` item per line, wrapped with a hanging indent of 2 more columns; a
  section with no items is left out. Issues are not numbered. After a blank line come the facts: `Confidence` (`low`,
  `medium` or `high`, when given), `Level`, `Time`, `Incident`, `Rounds`, `Calls`, `Tokens`, `Cost`, and the pattern
  lines. Pattern ids (`p7`) in the headline and the items are in `accent`. Text that is longer than a limit is cut at
  a word with `…`; an answer is never refused for its length. A reply with no issues (flat `what`, `cause` and
  `check`) becomes one issue titled by the headline. A snapshot from before the issues has no `issues`: its flat
  sections show under the headline, without a title line. A snapshot from before the headline (a summary and a cause)
  shows the summary as the headline and the cause as a `Cause` fact. In plain output each issue is a line
  `<level>: title [p83 p84]` with indented `- `, `- cause:` and `- check:` lines.
- A marked row (`Tab`) starts with `+` in `warn`, bold.
- Matches of the filter are `matched` in every pane.
- A muted pattern row (analysis view) is `dim` with a `⊘` mark, and it sorts last. An answer from `:ask` has the
  row label `ASK`.
  A marker from `:mark` has the row label `MARK` in `accent`, level info and `kind:mark`.

## Exceptions

- qf: the query is the prompt line (`> text`), not `/text█` in the status
  bar. qf is type-first: the prompt is always open.
- qf: the selection and preview colors come from its syntax theme
  (Monokai Extended Bright / Light). The roles above match its UI colors.
- cloudtail: log lines keep their own colors, so the selected row has the
  `▌` marker only, without the background.
- cloudtail: with several groups, each group tag has its own tint.
- annals: each session with lines in the overview conversation has its own
  tint, on its title (list row and conversation) and on the `#N` of its
  subagent rows.
- annals: a working row shows a braille spinner (⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏) in `warn` in place of `●`, at about 10 frames a second.
- annals: while agents work, the title bar ends with a right-aligned ` ⠹ N ACTIVE ` box in `warn` reversed.
- annals: an item pane opens below the conversation pane and follows its cursor; `Enter` hides or shows it.
- annals: code in the item pane uses qf's syntax themes (Monokai Extended Bright / Light); the diff and line-number markers keep their roles.
