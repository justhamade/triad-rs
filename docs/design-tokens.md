# Pawtrace design tokens

Pawtrace's pages read only CSS custom properties, never raw colours or sizes. The source of truth
is [`demo/pawtrace/pawtrace-web/assets/tokens.css`](../demo/pawtrace/pawtrace-web/assets/tokens.css):
one static file, joined with `app.css` into one stylesheet (`STYLESHEET` in `pawtrace-web/src/lib.rs`)
and served by `WebApp::stylesheet` at a content-hashed URL. The fonts go through `WebApp::asset`.
There is no Tailwind and no CSS-in-JS. If this page and that file disagree, the file is right. The values come from the
design files in [`demo/pawtrace/design`](../demo/pawtrace/design).

These are Pawtrace's tokens, not part of `triad-rs-web`. An app of your own brings its own
stylesheet. How the pages are tested is in [web.md](web.md#testing-contract).

## Themes

| Selector | What it sets |
|---|---|
| `:root`, `.brand-shop` | The shop, light. The default |
| `.brand-admin` | The back office: its own colours, IBM Plex fonts, smaller radii and controls |
| `[data-theme="dark"]` | Dark, for either brand, from the inspector palette. The back office adds a blue accent on top |
| `[data-theme="system"]` | Dark when the operating system asks for it (`prefers-color-scheme: dark`), light otherwise |

The theme toggle sets `data-theme`. The axe run checks colour contrast on every page and gallery
frame in both themes.

## Colour

The same names in every theme, so a component never knows which one it is in.

| Token | Shop | Back office | Dark |
|---|---|---|---|
| `--bg` | `#F5F6F8` | `#F4F5F7` | `#0E1013` |
| `--surface` | `#FFFFFF` | `#FFFFFF` | `#161A20` |
| `--ink` | `#14161A` | `#101828` | `#E6E8EB` |
| `--ink-2` | `#4A505C` | `#344054` | `#C3C8D0` |
| `--muted` | `#5B6170` | `#667085` | `#9AA3AF` |
| `--line` | `#E3E5EA` | `#DCDFE4` | `#262C35` |
| `--accent` | `#C2410C` | `#175CD3` | `#FB923C` (back office `#84ADFF`) |
| `--accent-strong` | `#9A3412` | `#1849A9` | `#FDBA74` (back office `#B2CCFF`) |
| `--ok` | `#23683F` | `#067647` | `#4ADE80` |
| `--warn` | `#8A5A00` | `#B54708` | `#FBBF24` |
| `--bad` | `#B42318` | `#B42318` | `#F87171` |
| `--info` | `#1E4E8C` | `#1849A9` | `#60A5FA` |

Each tone also has a `-soft` fill (`--ok-soft`, `--warn-soft`, and so on) for badges and alerts.
There are also `--surface-2`, `--surface-inverse`, `--ink-3`, `--ink-inverse`, `--line-strong`,
`--line-soft`, `--line-hover`, `--link`, `--link-hover`, `--selection`, `--violet` and
`--neutral-soft`.

**Charts** use `--chart-1` to `--chart-5`, in that order only. The shop order is orange, blue,
teal, amber, violet; the back office puts its blue first. Adjacent slots are checked for
colour-blind separation. Slot 4 is under 3:1 on white, so every chart also ships a table.
`--chart-ink-1` to `--chart-ink-5` are the text colours inside each filled mark, and
`--chart-grid` and `--chart-muted` are the axes and empty marks.

**The inspector drawer** is dark in every theme, with its own `--insp-*` tokens.

## Type

| Token | Shop | Back office |
|---|---|---|
| `--font-sans` | Inter | IBM Plex Sans |
| `--font-display` | Space Grotesk | IBM Plex Sans |
| `--font-mono` | JetBrains Mono | IBM Plex Mono |

The fonts are self-hosted latin `woff2` files in `assets/fonts` (OFL licensed, `OFL.txt`), with
`font-display: swap`.

| Group | Tokens |
|---|---|
| Size | `--text-11`, `-12`, `-13`, `-14`, `-15`, `-17`, `-20`, `-24`, `-30`, `-38`, `-44`, `-68`, named in px. The design's other sizes snap to the nearest step |
| Line height | `--leading-tight` 1.05, `--leading-snug` 1.3, `--leading` 1.5, `--leading-loose` 1.65 |
| Letter spacing | `--tracking-display` -0.02em, `--tracking-hero` -0.035em |

## Space, size and radius

| Group | Tokens |
|---|---|
| Space | `--space-2`, `-4`, `-6`, `-8`, `-10`, `-12`, `-14`, `-16`, `-18`, `-20`, `-24`, `-28`, `-32`, `-48`, `-56`, named in px. The design works on a 2px grid |
| Radius | `--radius-4`, `-6`, `-8`, `-10`, `-12`, `-14`, `-18`, `-24` and `--radius-pill` (999px) |
| Radius by role | `--radius-control`, `--radius-card`, `--radius-panel`: 10px, 18px, 18px in the shop and 6px, 8px, 8px in the back office |
| Control height | `--control-sm`, `-md`, `-lg`: 32, 44, 52px in the shop and 32, 36, 40px in the back office |
| Page width | `--page-max` 1280px |

## Shadow

| Token | Shop value |
|---|---|
| `--shadow-card` | `0 12px 20px -12px rgba(20, 22, 26, .4)` |
| `--shadow-lift` | `0 22px 40px -22px rgba(20, 22, 26, .4)` |
| `--shadow-accent` | `0 10px 24px -10px rgba(194, 65, 12, .6)` (back office: `0 8px 18px -10px rgba(23, 92, 211, .55)`) |
| `--shadow-toast` | `0 16px 32px -12px rgba(16, 24, 40, .25)` |
| `--shadow-drawer` | `0 -16px 40px -20px rgba(0, 0, 0, .5)` |
| `--ring` | `0 0 0 4px rgba(194, 65, 12, .14)`; back office `0 0 0 3px rgba(23, 92, 211, .15)` |

`data-theme="dark"` darkens the card, lift and toast shadows and tints the ring with its accent. `data-theme="system"` under a dark system setting darkens the card and lift shadows only; the toast keeps its light shadow.

## Motion and focus

| Token | Value |
|---|---|
| `--ease-out` | `cubic-bezier(.16, 1, .3, 1)` |
| `--ease-in-out` | `cubic-bezier(.645, .045, .355, 1)` |
| `--dur-fast`, `--dur`, `--dur-slow` | 150ms, 250ms, 700ms |

Every animation in `app.css` sits inside `prefers-reduced-motion: no-preference`, so nothing
moves when motion is reduced.

Focus is a 2px `--accent` outline with a 2px offset (`:focus-visible` in `app.css`), in every
theme.
