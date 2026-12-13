# PB-061 design concepts

Step 1 of PB-061 (D-051): five distinct whole-app design concepts for the
Product Owner to compare and pick from. Nothing in the app changes until the PO
picks one. Step 2 then builds the chosen concept as design tokens, the app
shell, and shared controls, and moves Chat and Provider settings onto them.

## The pick

The PO picked **Tidewater** (D-053), with these changes now in its mockup:

- Send and Cancel are bare icons inside the message box, with no button
  shape behind them, in one place: an up arrow when idle (dimmed while the box
  is empty) and a stop square while a reply streams.
- The message box grows with its text up to 40% of the chat's height and only
  then scrolls. Enter sends; Shift+Enter adds a line.
- While a reply streams, a pulsing dot and "Writing…" sit on a line under
  the message instead of inline. Per-message timestamps go on that line later,
  shown or hidden by a user setting (PB-065).

The other four concepts stay here for reference.

## How to view

Open `index.html` through any static file server, for example:

```powershell
python -m http.server 8613 --bind 127.0.0.1 --directory "docs/design/pb-061"
```

Then browse to <http://127.0.0.1:8613/>. The pages load their scripts from
`shared/`, so opening the files straight from disk may show empty screens in
some browsers.

Each concept page has:

- its own navigation rail, which switches between **Chat**, **Providers**, and
  **Workspace**;
- a grey review bar in the top-right corner (not part of any design) to switch **Light**
  and **Dark** and to show the concept at **1280 × 800** (the default window)
  or **800 × 600** (the window's minimum).

The URL keeps the view, for example `3-patchbay.html#screen=settings&theme=light&size=min`.

## What every concept shows

The content is shared (`shared/content.js`), so the five differ only in design:

- **Chat** with an earlier turn, the "Context compacted" note, a finished reply
  with its collapsed thinking and a code block, and a reply still streaming
  with its thinking open. The controls are the ones the app has today:
  provider, the thinking switch, reasoning level, and New conversation. The
  meter uses one consistent example: 22,610 of 29,491 input tokens (77%),
  pressure level 2, a 40,960-token window with 8,192 kept for the reply.
- **Providers**: three profiles and the editor with every field the app has
  today (connection, limits, the two budget sliders, capabilities, thinking).
- **Workspace**: the shell with the grid areas the later sprints fill: file
  explorer and editor (Sprint 10), the bottom panel with Terminal, Tool log,
  and Context inspector (Sprint 11), and chat on the right (ED-1). The contents
  are placeholders to show proportions only.
- The Sprint 1 event log appears only as a "dev build" rail item, as D-051 asks.

## The five concepts

### 1. Strata

Mineral and quiet, dark first. The context window is sediment: layers settle
from the bottom up, compaction presses old layers thin, and the reply reserve
is open space at the top.

- **Colour (dark):** basalt `#1d2024` background, `#24282d` surface, limestone
  text `#e5e3dd`, ochre accent `#d6a54f`, shale blue `#6f8ea9`, lichen `#7f9670`.
  The light theme uses the same minerals on a cool grey `#e9eae6`.
- **Type:** Archivo throughout; titles use its width axis expanded, rail labels
  narrowed. JetBrains Mono for code only.
- **Layout:** icon rail with labels, conversation left-aligned in a 78-character
  column, and a full-height context column on the right edge.

  ```
  ┌────┬──────────────────────────────┬────┐
  │ ▤  │ Chat      provider  thinking │ 77%│
  │Chat│                              │░░░░│  reply reserve
  │ ⚙  │ ▌ your message               │----│  safety margin
  │ ▣  │ reply …                      │    │  free
  │    │ ▒▒ compacted ▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒ │████│  tool output
  │    │ [ composer               ]   │████│  conversation …
  └────┴──────────────────────────────┴────┘
  ```
- **Signature:** the strata column. Its bands are the CX-12 categories, with
  tick marks at the three pressure levels. The compaction note in the
  transcript is drawn as a pressed, hatched layer to match.
- **Providers:** profile list beside the editor (master and detail).

### 2. Tidewater

Calm and plain-spoken, light first. The design is built around legibility for
long reading sessions.

- **Colour (light):** fog `#e9f1ef`, surface `#f8fbfa`, deep-water text
  `#13363b`, kelp accent `#23655c`, sea glass `#cfe6e0`, buoy amber `#c98a00`.
  Dark is night water `#0f2125` with sea-glass accents.
- **Type:** Atkinson Hyperlegible Next for text and Atkinson Hyperlegible Mono
  for code, both chosen because they keep similar letters (l, 1, I, 0, O)
  apart.
- **Layout:** a labelled rail (words and icons) that narrows to icons when space
  is short; the conversation is a centred reading column. The model controls
  read as one sentence of inline choices instead of a row of boxes.
- **Signature:** the tide line. The composer's top edge fills with how full the
  context is, and turns amber past the level-2 mark. Beside it the state is
  said in words: "Room for about 6,881 more tokens", "Trimming old tool output".
- **Providers:** one calm column: the profile list, then the editor below.

### 3. Patchbay

A studio rack for a model: dense, precise, and made for long sessions. Dark
first.

- **Colour (dark):** chassis `#262421`, panel `#302e2a`, silkscreen text
  `#ece6d8`, amber `#ffb23a`, LED green `#69d27a`, LED red `#ff5a47`. The light
  theme is brushed aluminium `#d6d3cb`; the meters stay in dark wells in both
  themes, the way hardware meters do.
- **Type:** Barlow for text, Barlow Semi Condensed for labels and titles, IBM
  Plex Mono for code and for typed values in fields.
- **Layout:** compact icon rail with tooltips, a control strip across the top,
  role labels in a gutter left of each message, and a channel strip on the
  right. Below 1000 px wide the strip becomes one horizontal LED meter above
  the composer.
- **Signature:** the channel strip. One LED channel per context category and a
  master meter that lights amber and red at the pressure levels, with exact
  numbers and an "Open inspector" button underneath. It is the context
  inspector's summary, always on screen.
- **Providers:** a rack of panels (connection, limits, budget, capabilities,
  thinking) in two columns, so the whole profile fits on one screen.

### 4. Fold

Catalysta folds finished work into summaries instead of throwing it away. This
concept draws that literally. Light first.

- **Colour (light):** desk `#e7e8ee`, paper `#fbfbf8`, indigo ink `#1d285a`,
  marker teal `#0f766a`, highlighter `#f2d14b`, folded paper `#6c78ad`. Dark
  is a night desk `#121528` with indigo paper.
- **Type:** Recursive for everything. Its mono axis sets the code, its casual
  axis softens thinking and hints, and titles use a little of both.
- **Layout:** folder tabs down the left edge (the rail), where the open tab
  joins its sheet. Each screen is a sheet of paper on the desk. Your messages
  are notes with a turned corner.
- **Signature:** the fold. The compaction note is a pleat across the whole
  sheet. The meter is a paper strip whose summarized part is folded, with
  dotted free space and a hatched part kept for the reply.
- **Providers:** each profile is a folder tab over one editing sheet. "Use for
  new chats", Duplicate, and Delete sit on the sheet. Duplicate is new and is a
  proposal only.

### 5. Cobalt

Confident and friendly, light first. A solid colour rail and round shapes, with
radii graded by size: pills for controls, large curves for panels, small for
fields.

- **Colour (light):** ice `#eef0fc`, white surface, ink `#0e1240`, cobalt
  `#2b3de0`, mint `#12a66f`, amber `#d98a00`, coral `#df3f3c`. Dark is deep
  navy `#0b0e2a`, and the rail stays cobalt.
- **Type:** Unbounded for titles, Schibsted Grotesk for text, Martian Mono for
  code.
- **Layout:** a filled cobalt rail, pill-shaped model controls, your messages in
  cobalt bubbles on the right, and a large rounded composer.
- **Signature:** the ring. The context meter is a ring around the Send and
  Cancel button, so how full the window is sits where you act. Its colour
  follows the pressure level (mint, amber, coral), with gaps marking the
  thresholds. A line below says it in words.
- **Providers:** profile tiles with an "In use" tag, then one editor panel with
  section names in a left column.

## How the concepts were kept apart

Each concept was checked against the looks that generated designs fall into by
default, and one was changed:

- Patchbay started as near-black with one amber accent, which is a common
  default. It became a warm mid-dark chassis, with meters that carry meaning in
  three LED colours.
- None uses all-caps labels, numbered markers, or a cream background with a
  serif. Monospace is used only for code and typed values.
- Each concept puts its boldness in one place (the column, the tide line, the
  channel strip, the fold, the ring) and keeps the rest quiet.

## What the choice means for step 2

- **Data the core does not send yet.** Strata, Patchbay, and Fold show the
  meter split by category (system and tools, pinned, summaries, conversation,
  tool output). Today `getContextUsage` returns only the estimate, the input
  budget, and the window. Until the inspector data exists (CX-12), step 2 would
  draw one band for "used" in the chosen concept's style, with the categories
  arriving with the inspector. Tidewater and Cobalt need nothing new. The
  pressure level can be worked out in the frontend from the estimate, the
  budget, and the default levels (50, 70, 85%), or the core can send it.
- **Proposals beyond today's behaviour.** Strata's column and Patchbay's "Open
  inspector" open the inspector, which does not exist yet; until it does they
  only show their tooltip. Cobalt's ring doubles as the Send and Cancel button.
  Fold adds a Duplicate action. Each of these can be dropped without changing
  the concept.
- **Fonts.** The mockups load fonts from Google Fonts for review only. The app
  would bundle the chosen fonts so it stays local-first. All the families used
  are under the SIL Open Font License.
- **Mixing.** Parts can be combined (for example, Tidewater's plain-language
  meter text under another concept's meter), but each concept is designed as a
  whole, so a mix should keep one concept's colour and type.
