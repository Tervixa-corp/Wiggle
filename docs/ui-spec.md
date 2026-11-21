# Interface specification — Classic (opencode) and Modern (Freebuff)

Derived from the reference trees cloned to `/tmp/ref-study` (outside this repository):
`anomalyco/opencode@ba5bbef` (MIT) and `CodebuffAI/freebuff@1279576` (Apache-2.0).
No reference code is vendored; the geometry, tokens and interaction states below are
transcribed, and the components are reimplemented in this project's React codebase.

## 1. Classic — opencode's `vertical` tab layout

Source of truth: `packages/app/src/shell/shell.tsx` (`verticalTabs`, `organizedSidebar`),
`packages/app/src/shell/titlebar/titlebar.css`, `tab-nav.css`, `packages/app/src/index.css`,
`packages/ui/src/theme/v2/mapping.ts`, `packages/app/src/settings/settings.css`.

`appearance.tabLayout()` has three values, and Classic implements all three:

| value | layout |
| --- | --- |
| `vertical` (default) | session list down the left column; files below it |
| `horizontal` | no session list; sessions become a tab row above the pane tabs |
| `inbox` | only sessions, each with a message count, headed "Inbox" |

```
┌────────────────────────── shell inset 8px ─────────────────────────────┐
│ ┌───── 240px ─────┐┌──────────── session ───────────┐┌──── 360px ────┐ │
│ │ TW  Tervixa   + ││ session name  branch  model  ▤ ││ Files Terminal│ │
│ │ ▸ workspace   ⌄ ││────────────────────────────────││ Preview Context│ │
│ │ ⌕ search        ││                                ││ workspace  749 │ │
│ │ SESSIONS     3  ││        transcript              ││ ⌕ filter files │ │
│ │ ▌ session   12  ││                                ││ ▸ .freebuff    │ │
│ │   session    4  ││                                ││ ▸ apps         │ │
│ │                 ││        composer                ││ ▸ crates       │ │
│ │ ⚙ Settings  ⌘K  ││                                ││ ▸ server       │ │
│ └─────────────────┘└────────────────────────────────┘└────────────────┘ │
└──────────────────────────────────────────────────────────────────────────┘
```

**Every pane lives in the right panel** — Files, Terminal, Preview and Context are
its tabs, in both appearances. The left column holds sessions only. Nothing but
the transcript, editor or agent view occupies the centre.

### Measurements

| element | value | source |
| --- | --- | --- |
| shell inset (all sides) | `8px` (`1px` top on Windows desktop) | `shell.tsx` `--shell-inline-inset`, `--shell-top-inset` |
| sidebar width | `240px` default, `136px` min, `640px` max | `shell.tsx` `tabsWidth` + `ResizeHandle min/max` |
| sidebar content padding | start `11px`, end `3px` | `--sidebar-inset-start/end` |
| session row height | `40px` comfortable, `26px` compact | derived from `tab-nav.css` row geometry (`height: 45px` for the tab row, minus the outer gap) |
| row radius | `6px` | `tab-nav.css` `rounded-[6px]` |
| fast icon hit area | `44×44px` | `titlebar.css` |
| session frame radius | `10px` | timeline frame radius in `index.css` |
| session header end padding | `10px` vertical / `12px` horizontal | `--session-header-inset-end` |
| type scale | `13px` body, `12px` meta, `11px` group labels | `index.css`, `tab-nav.css` |
| responsive cut | `≤767px` — no vertical sidebar | `shell.tsx` `createMediaQuery` |

### States

| state | Classic treatment |
| --- | --- |
| default row | transparent background, `--v2-text-text-muted` |
| hover | one surface step: `--v2-overlay-hover` over the column, text → `--v2-text-text-base` |
| active row | `--v2-background-bg-layer-01`, text `--v2-text-text-base`, 2px accent bar on the inline-start edge |
| pressed | `--v2-overlay-pressed` |
| keyboard focus | `inset 0 0 0 2px` focus blue, radius inherited — never a square outline |
| selected tab | layer-01 surface + accent dot |
| disabled | 40% opacity, no pointer |

### Tokens

| role | dark | light |
| --- | --- | --- |
| column background (`bg-deep`) | `#161616` | `#f2ede1` |
| session surface (`bg-base`) | `#242424` | `#faf6ec` |
| hover / active surface (`layer-01`) | `#3a3a3a` | `#efe7d7` |
| border muted / base / strong | white 8 / 10 / 20% | warm-black 8 / 12 / 22% |
| text base / muted / faint | `#fafafa` / `#aeaeae` / `#808080` | `#242424` / `#5c5c5c` / `#808080` |
| focus accent | `#5b7cfa` | `#2f56d6` |

The only chromatic accent is the focus blue. Everything else is the neutral ramp.

## 2. Modern — Freebuff Desktop

Implemented from the token sheet already in `apps/desktop-ui/src/styles/freebuff.css`
(transcribed from the Desktop renderer). The public `CodebuffAI/freebuff` mirror contains the
CLI/TUI and the agent runtime only — **there is no desktop renderer in the public tree**, so
this layout is matched to the token sheet and visual comparison, not copied from the repository.

| element | value |
| --- | --- |
| activity rail | `52px` |
| shell inset | `8px` |
| top tab row | `44px` |
| workspace corner | `24px` with a `5px` ledge |
| surface ramp | canvas `#0a0a0a`, surface `#171717`, raised `#212121`, border `#262626` |
| brand | `#6da34d` |
| type | 13px UI, 15px composer |

Structure: one 44px top row carrying the `Code | Chat` switch, a tab per open session or
file (close button, middle-click close, active tab raised) and a `+` that starts a new
chat, beside the window controls; then the 52px rail, the left column (workspace, New
chat / New project, sessions), the centre, and the right panel with Files / Terminal /
Preview / Context. Same state vocabulary as Classic: one surface step on hover, selected
surface plus text step on click, focus ring only for keyboard.

## 3. Focus rings (the reported defect)

`packages/app/src/index.css` draws the timeline ring on an overlay with
`border-radius: 10px; outline: 2px solid …; outline-offset: -2px`, and removes the
viewport's own outline. The rule this project had — `.wg-app :focus-visible { outline: … }` —
paints a rectangle around the composer's `<textarea>`, which is square even though its
container is rounded, so clicking the composer showed a square border.

Fix, applied to both shells:

```css
.composer-box textarea:focus-visible { outline: none; box-shadow: none; }
.composer-box:focus-within { box-shadow: 0 0 0 1px var(--focus-line); } /* follows the 8–12px radius */
```

Every other rounded control gets the ring on the rounded element (`box-shadow`, which
inherits the element's own radius) rather than on an inner square child.

## 4. Verification targets

- Composer ring follows the corner at 1440×900 and 1000×760, both schemes.
- Classic: sidebar 240px, shell inset 8px, frame radius 10px, no titlebar, no top tab strip.
- Comfortable row pitch ≥ 32px; compact ≤ 26px.
- Hover changes exactly one surface step; click adds no outline.
- Modern: rail 52px, tab row 44px, corner 24px.
