---
title: The demo.toml DSL
description: Every table and timeline action in a demo score — demo, env, typing, layout, panes and the timeline.
order: 4
---

# The `demo.toml` DSL

A score is a TOML document with four areas: metadata, the (optional) sandbox env,
the typing parameters, the canvas layout, and the timeline.

## `[demo]`

```toml
[demo]
name = "my-demo"          # used for the output filename
output_dir = "./dist"     # default
speed = "2x"              # how this demo is published; omit for 1x
targets = ["gif", "mp4"]  # formats to build; omit for the defaults (gif, mp4; svg is opt-in)
# prompt = "\[\e[32m\]❯\[\e[0m\] "   # custom prompt; omit for the default `$ `
```

`speed` and `targets` say **how this demo is meant to be exported**, so the next
person to rebuild it gets the same result without knowing which flags you used.
A demo is usually recorded at a comfortable pace and published faster, and
without this the multiplier survives nowhere: the published file's duration is
the only remaining evidence of it.

Both are defaults, not locks — `--speed` and a positional target still win:

```sh
demo export demo.rec              # 2x and gif+mp4, per the score above
demo export gif demo.rec          # 2x, gif only
demo export demo.rec --speed 1x   # the recorded pace, both formats
```

`prompt` is bash `PS1` syntax, so colours (`\[\e[36m\]…\[\e[0m\]`) and escapes
like `\w` work. The built-in default is the plain Linux `$ `. Export always forces
this prompt over your rc files, so a demo never leaks `user@host`. The pixel
targets (gif/mp4) render a green-arrow `❯` and a handful of common prompt symbols,
so a custom prompt rasterizes too; very exotic glyphs may not.

## `[env]` (optional)

A sandbox for an isolated, reproducible run. Scripts run **before** the clock
starts (setup) and **after** the timeline (teardown), so their output is not
captured.

```toml
[env]
isolated = true
setup_script = "mkdir -p /tmp/demo-sandbox && cd /tmp/demo-sandbox"
teardown_script = "rm -rf /tmp/demo-sandbox"
requires = ["GITHUB_TOKEN"]   # env vars export needs; values come from your shell
```

`requires` lists environment variables the export run needs — typically a token
that lets a flow skip a secret prompt (so the demo stays reproducible without
storing the secret). The values come from whoever runs `export`; the score never
holds them. `demo record` validates the score before running and fails if a
required variable is unset.

## `[typing]` (optional)

Controls the humanized per-character jitter applied to `type` steps that set
`human_salt = true`.

```toml
[typing]
base_ms = 80     # base speed, ms per character
salt_ms = 15     # max jitter ±, ms
seed = 42        # omit for a random feel; set for reproducible output
```

## `[[sources]]` (optional)

The content sources a demo can show: the terminal (`main`) and any browser pages
(repo, docs, localhost, a local PDF). The `demo capture` wizard writes them;
during a capture, `demo focus <source>` reveals them. Authoring them by hand
works too.

```toml
[[sources]]
id = "main"
type = "terminal"

[[sources]]
id = "docs"
type = "browser"
url = "https://docs.example.com"
# theme = "dark"        # emulated colour scheme: "light" | "dark"
```

## `[layout]` and `[[layout.panes]]`

The canvas (pixels) and the panes placed on it.

```toml
[layout]
width = 1920
height = 1080
fps = 15               # 15, 24, or 30 — set at capture via --fps
line_height = 1.0      # gif/mp4 line spacing × font size; 1.0 connects box-drawing
background = "#0b0f14"

  [[layout.panes]]
  id = "console"        # unique id, referenced by the timeline
  type = "terminal"     # "terminal" | "browser"
  x = 0
  y = 0
  width = 960
  height = 1080
  font_family = "JetBrains Mono"   # terminal only: one of the bundled fonts
  #   (DejaVu Sans Mono, JetBrains Mono, IBM Plex Mono, Liberation Mono,
  #   Ubuntu Mono, Sometype Mono); the wizard's display strings work too
  font_size = 16              # terminal only, must be > 0
  # font_file = "/path/to/SometypeMono.ttf"  # terminal only: a font file for
  #   this pane alone (any extension); wins over font_family, ignored by browsers

  [[layout.panes]]
  id = "preview"
  type = "browser"
  x = 960
  y = 0
  width = 960
  height = 1080
  url = "file:///tmp/demo-sandbox/output.pdf"   # browser requires a url
  # theme = "dark"       # emulated colour scheme: "light" | "dark"
  # reveal_at = 3.5      # visibility window (seconds): overlay shows from here…
  # hide_at = 8.0        # …until here (omit either for "from the start"/"to the end")
```

`demo record` validates the score before it runs: pane ids are unique, panes fit
the canvas, browser panes have a `url`, `layout.width` and `layout.height` are
each larger than zero and even, every pane's `width` and `height` are each
larger than zero, `font_size` (layout or terminal pane) is larger than zero when
set, `line_height` is a number above 0, `font_family` (layout or terminal pane)
names a bundled font when set, every terminal pane fits at least one cell,
and every `font_file` exists, reads and parses as a font (whatever its
extension).

`reveal_at`/`hide_at` (browser panes) window a pane in time: the terminal is the
always-on background and each browser pane overlays it only inside its window —
this is what a live `demo focus` records, and how switching views (or going back
to the terminal) renders.

`ignore_speed` (browser panes, optional, default `false`) exempts a pane from the
export speed multiplier. A PDF pane with `ignore_speed = true` pans at the 1x cap
(1200 px/s) regardless of `--speed`, while the rest of the demo still accelerates.
Use it for a document that should remain readable at any export speed.

```toml
  [[layout.panes]]
  id = "pdf-r1"
  type = "browser"
  x = 0
  y = 0
  width = 960
  height = 1080
  url = "file:///tmp/demo-sandbox/output.pdf"
  ignore_speed = true   # pan at the 1x cap even when the demo is exported at 2x
```

`line_height` (optional, default `1.0`) is the line spacing as a multiple of the
font size. It accepts any number above 0 with no clamping: `1.0` makes
box-drawing characters (`│ ─ ┌ ┘ …`) join into continuous lines for TUIs, lower
values (e.g. `0.8`) pack rows tighter, higher values (e.g. `1.25`) give airier,
prose-style spacing. Even at `1.0`, tails below the baseline (`p`, `y`, `[`, …)
draw complete: a glyph may use pixels of the neighbouring row rather than being
cut at its own row's edge. Zero, negative and non-numeric values are rejected
by validation.

Every export (`gif`, `mp4`, `svg`) is exactly `[layout]` `width` x `height`;
the canvas outside the panes is filled with `[layout]` `background`. Each
terminal pane draws at its `x`, `y`, `width`, `height`, and its text grid is
derived from the pane — never the other way round:

```text
cols = floor(width / cell_w)
rows = floor(height / (font_size * line_height))
```

`cell_w` is the advance width of `M` at `font_size` in the pane's font, kept
as a float until the floor. Text starts at the pane's top-left corner.

`font_file` (terminal panes only) is the path to a TrueType or OpenType font
file for that pane alone, whatever its extension. It wins over `font_family`
for rendering, but a `font_family` that is set must still name a bundled font;
without it the pane uses its `font_family` (else the layout's, else the default).
Every export of the pane uses it, and the `svg` target embeds it.
Browser panes ignore it.

## `[[timeline]]`

Steps share one timeline, each tagged by `action`:

| `action` | Fields | Meaning |
|---|---|---|
| `focus` | `pane` | Make a pane the active input target. |
| `type` | `text`, `human_salt?` | Type into the focused terminal. |
| `keypress` | `key` | Press a named key (see the key-names table below). |
| `wait` | `duration_ms` | Hold for a fixed time. |
| `wait_for_stdout` | `match`, `pane?` | Block until a substring appears in the raw output. |
| `wait_for_quiet` | `quiet_ms`, `max_ms?` | Block until the output has been silent this long. |
| `wait_for_screen` | `match`, `timeout_ms?` | Block until a pattern is visible on the rendered screen. |
| `caption` | `text` | Show an on-canvas step label (empty `text` clears it). Rendered on `gif`/`mp4`. |
| `secret` | `prompt` | Re-supply a secret at this point on `demo record` (the value is asked for, never stored). |
| `scroll` | `direction`, `velocity?`, `duration_ms`, `pane?` | Scroll a browser pane. `direction` is `up` or `down` (default `down`); `up` starts at the bottom and pans to the top. `velocity` is `constant` (linear, default) or `ease_in_out` (smooth acceleration/deceleration). When several scroll steps target the same pane, the first wins. |
| `terminate` | — | End the demo. |

### `keypress` key names

Every name the normalizer can write — and the only names `demo record` accepts:

| Keys | Names |
|---|---|
| Submit and edit | `enter` (also `return`), `tab`, `space`, `esc` (also `escape`), `backspace` |
| Arrows | `up`, `down`, `left`, `right` |
| Navigation | `home`, `end`, `insert`, `delete`, `pageup`, `pagedown` |
| Function keys | `f1` … `f12` |
| Shifted Tab | `shift-tab` |
| Ctrl plus a letter | `ctrl+a` … `ctrl+z` |
| Alt plus a character | `alt+a` … `alt+z`, `alt+0` … `alt+9` |
| A modifier plus an arrow, navigation, function, `enter`, `tab`, `space`, `backspace`, letter or digit key | `shift-`, `alt-`, `ctrl+`, `ctrl+shift-`, `ctrl+alt-`, `ctrl+alt+shift-` or `alt+shift-` in front — e.g. `shift-up`, `ctrl+f5`, `alt+shift-left`, `shift-enter`, `shift-a` |
| A single character | sends itself |

An unknown name fails `demo record` and validation with the step number and the key name. The runner never substitutes `enter` for a name it does not know.

Every step carries a `# N. summary` comment with its 1-based number and the
same one-line summary `demo edit` shows, so you can count entries when adding
a step by hand. Every command that writes a score renumbers them from the
current order; reading a score ignores them, so old, wrong or missing numbers
load the same.

```toml
# 1. focus → console (reveal)
[[timeline]]
action = "focus"
pane = "console"

# 2. type "cargo build --release"
[[timeline]]
action = "type"
text = "cargo build --release"
human_salt = true

# 3. keypress enter
[[timeline]]
action = "keypress"
key = "enter"

# 4. wait_for_stdout "Finished"
[[timeline]]
action = "wait_for_stdout"
match = "Finished"

# 5. terminate
[[timeline]]
action = "terminate"
```
