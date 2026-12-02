# Layout system

> **Status.** Part 1 (the audit and the owner complaints X1-X10, M1-M2) is historical: it describes the retired GPUI screens, and `rosty_ui` names in it are the old implementation. Part 2 (spacing, safe area, sheets, anatomy) is the spec the Kotlin `:design` module implements; see [kotlin-ui/architecture.md](../kotlin-ui/architecture.md).

One shared layout system for Phone, Messages, Contacts and Stops. Part 1 audits the
current screens. Part 2 is the spec that `rosty_ui` implements (`layout` tokens and
geometry, `PageHeader`, `ListRow`, `AvatarStack`, `FilterChipRow`, `SectionHeader`,
`EmptyState`, one bottom-inset function). All numbers are dp (1 dp = 2 px in the
412 x 915 dp headless shots).

Screens are cited by PNG name from the retired GPUI headless shots (the shot tool and the committed contact sheets were
deleted in E8.6). The Kotlin apps' reference screenshots are the Roborazzi goldens under `android/<module>/screenshots/`.
The owner's device
shot of the Messages inbox is called "device shot" below (`054d28c4-image.jpg`, dark,
Xiaomi, gesture navigation).

---

## Part 1. Audit

### Cross-app problems (seen in every app)

| # | Problem | Evidence |
|---|---------|----------|
| X1 | No safe-area handling. Large titles use a hard `pt 56`, the tab bar sits at `bottom 12` and ignores the system bottom inset, so on a gesture-nav phone it lands on the gesture handle. | device shot (bar over the handle), `messages/01-inbox-dark.png`, `contacts/01-list-dark.png`, `phone/03-recents-dark.png`, `stops/06-saved-list-dark.png` |
| X2 | Scrollable content has no bottom inset for the floating bar, so the last row is hidden under it. Only Phone passes `safe_bottom`; Messages' tail, Contacts and Stops do not. | device shot (last row "Yig..." behind the bar), `messages/01-inbox-light.png` (row "Halı Saha" under the bar), `contacts/01-list-dark.png`, `contacts/04-groups-dark.png`, `stops/06-saved-list-dark.png`, `stops/11-settings-dark.png` |
| X3 | Vertical rhythm is inconsistent. Avatars are 44 dp, `list_row` is `min_h 58` / `py 8`, the inbox row is `py 8`, the chip row `py 6`. Separators are full-bleed in the inbox but inset elsewhere, 0.5 dp in one place and 0.33 dp in another. | `messages/01-inbox-dark.png` vs `messages/07-new-conversation-dark.png` vs `contacts/01-list-dark.png` |
| X4 | Tab bar puck is hand-computed inline. It grows past the 4 dp inner edge of the bar under press or stretch and looks off-centre or double-rimmed. | device shot (the selected puck is offset left and clipped), `messages/01-inbox-light.png`, `phone/01-keypad-empty-dark.png`, `stops/01-trip-idle-dark.png` |
| X5 | Secondary text is too faint. Kit `secondary_label` on white is 3.4:1, and the Phone and Stops settings rows use even smaller and fainter captions. | `phone/12-settings-light.png`, `stops/11-settings-light.png`, `messages/12-settings-light.png`, `contacts/13-settings-light.png` |
| X6 | Header action buttons are bigger and heavier than the 34 dp title they sit next to, and have no shared baseline with it. Messages shows three (mark read, search, compose). | device shot, `messages/01-inbox-light.png`, `phone/01-keypad-empty-dark.png` (gear and shield), `contacts/01-list-dark.png` |
| X7 | Selected states in light mode are pale accent on near-white (about 2.5:1), for chips, segmented controls and the selected tab. | `messages/01-inbox-light.png` ("All"), `phone/04-recents-missed-filter-light.png`, `phone/12-settings-light.png` (Haptics), `stops/09-map-options-light.png` |
| X8 | Empty states are a bare line of text with no icon, no hierarchy and no action. | `messages/03-inbox-empty-dark.png`, `contacts/10-trash-empty-dark.png`, `phone/06-contacts-search-typing-dark.png` |
| X9 | Sheets and dialogs differ per app (grabber present or missing, radii, margins, action heights). | `phone/13-setup-sheet-dark.png`, `stops/07-saved-stop-sheet-dark.png`, `stops/12-qr-sheet-dark.png`, `contacts/12-qr-sheet-dark.png`, `messages/11-row-menu-dark.png` |
| X10 | Every overlay (row menu, delete confirm, sheets, call details, setup) is see-through: the blurred content behind is readable through the panel and competes with its text. Overlays move to the `thick` material (2.15). | `messages/11-row-menu-dark.png`, `phone/09-call-details-dark.png`, `phone/13-setup-sheet-dark.png`, `stops/07-saved-stop-sheet-dark.png`, `contacts/12-qr-sheet-dark.png` |

### Messages

| # | Problem | Screen |
|---|---------|--------|
| M1 | Status row: the stack of three 26 dp avatar rings is forced into a 44 dp slot but needs about 46 dp plus ring strokes (26 + 10 + 10), so it spills about 8 dp over the "Status" title and the "3 new updates" text. The trailing "3" is a bare grey number. | device shot, `messages/01-inbox-dark.png`, `messages/01-inbox-light.png`, `messages/09-status-dark.png` |
| M2 | Filter chips wrap onto two rows (`flex_wrap`). Each is a 44 dp pill with the count glued to the label ("SMS 277", "WhatsApp 230"), so chips are wide and the list starts about 120 dp lower. | device shot, `messages/01-inbox-dark.png`, `messages/01-inbox-light.png`, `messages/01-inbox-dark-small.png` |
| M3 | The selected chip "All" is accent at 22% opacity with accent text: low contrast in dark and about 2.5:1 in light. | device shot, `messages/01-inbox-light.png`, `messages/02-unread-filter-light.png` |
| M4 | Every chat row repeats a large green "WhatsApp" or blue "SMS" pill before the preview. It takes about 70 dp of preview width, rows with both channels show two pills, and the preview is truncated to a few words. | device shot, `messages/01-inbox-dark.png`, `messages/01-inbox-light.png`, `messages/02-unread-filter-dark.png` |
| M5 | The Spam row is a saturated orange 44 dp "!" disc above all real chats. It is the loudest element on the screen. | device shot, `messages/01-inbox-dark.png`, `messages/10-spam-folder-dark.png` |
| M6 | Floating tab bar covers the last row, and the Messages `Tail` item has no inset. | device shot, `messages/01-inbox-dark.png`, `messages/01-inbox-light.png` |
| M7 | Header: three glass buttons of about 44 dp on a 34 dp title. The time column is accent coloured in light (15:35) and grey in dark, and unread badges are not aligned to a trailing column (they sit at different x depending on the time width). | `messages/01-inbox-light.png`, device shot |
| M8 | Row text has three baselines (title, pill, preview) and the OTP "Copy 731924" chip sits at an arbitrary indent under the row. | `messages/01-inbox-light.png` (GARANTI row) |
| M9 | Search results and "No Results" use tiny captions, and the search field and Cancel button are not on the 16 dp margin grid. | `messages/08-global-search-dark.png`, `messages/08-global-search-light.png` |
| M10 | Conversation list in "New message" uses a different avatar size and row height than the inbox, with secondary lines too small to read. | `messages/07-new-conversation-dark.png`, `messages/07-new-conversation-light.png` |
| M11 | Settings page: group labels and descriptions are tiny and low contrast, and rows are denser than elsewhere. | `messages/12-settings-dark.png`, `messages/12-settings-light.png`, `messages/13-whatsapp-link-dark.png` |
| M12 | Conversation screens: the header chips ("WhatsApp", mute, more) are cramped, and the last bubble is close to the composer. | `messages/04-conversation-sms-dark.png`, `messages/05-conversation-whatsapp-group-dark.png`, `messages/06-composer-typing-dark.png` |
| M13 | Row context menu is a long unstructured list over a blurred inbox, and has no grabber or spacing groups. | `messages/11-row-menu-dark.png`, `messages/11-row-menu-light.png` |
| M14 | Row menu lists duplicate items for merged threads (a WhatsApp and an SMS thread of one person each add Mute, Mark read, Delete, ...), so the same label appears twice. Keys must be unique per menu; merge the two sources with `MenuModel::dedup_by_key` (2.15). | `messages/11-row-menu-dark.png`, `messages/11-row-menu-light.png` |

### Phone

| # | Problem | Screen |
|---|---------|--------|
| P1 | Keypad: the dial keys are visually small next to the free space, the gear and shield buttons are crammed in the top corner at a different size than the title, and the call button floats close to the tab bar. | `phone/01-keypad-empty-dark.png`, `phone/01-keypad-empty-light.png`, `phone/01-keypad-empty-dark-small.png` |
| P2 | Recents: rows are 44 dp avatar on a 58 dp row, so they are tighter than Messages. The filter chips are tiny, text-only and low contrast; the info icon at the right is not a 44 dp target. | `phone/03-recents-dark.png`, `phone/03-recents-light.png`, `phone/04-recents-missed-filter-light.png` |
| P3 | Recents rows: the missed line is red at small size (13 dp or less) and the time column is faint and not aligned across rows. | `phone/03-recents-dark.png` |
| P4 | Contacts: section index letters are tiny, the A-Z gutter is not reserved so row text can run under it, and the last rows sit under the tab bar. | `phone/05-contacts-list-dark.png`, `phone/05-contacts-list-light.png` |
| P5 | Search field is a thin outline with a faint placeholder, 36 dp tall (under the 44 dp minimum), and is not on the 16 dp margin. | `phone/06-contacts-search-typing-dark.png`, `phone/03-recents-light.png` |
| P6 | Favourites: the tiles are an uneven grid (gaps differ horizontally and vertically), the "Frequent" row has tiny avatars with 10 dp captions. | `phone/07-favorites-dark.png`, `phone/07-favorites-light.png` |
| P7 | Contact detail: action circles are small and their labels are about 10 dp. Section labels are faint. | `phone/08-contact-detail-dark.png`, `phone/08-contact-detail-light.png` |
| P8 | Call details sheet: rows are dense, the destructive "Delete call history" is as loud as the primary action, and nothing is grouped. | `phone/09-call-details-dark.png`, `phone/09-call-details-light.png` |
| P9 | In-call and incoming screens: control labels are about 10 dp and secondary text is faint. Layout is otherwise fine and is out of scope for the grid except margins. | `phone/10-incall-dark.png`, `phone/11-incoming-dark.png` |
| P10 | Settings: row captions are tiny and low contrast, groups run into the bottom bar with no inset, segmented controls are low contrast in light. | `phone/12-settings-dark.png`, `phone/12-settings-light.png` |
| P11 | Setup sheet: card list on a blurred keypad, row subtitles under 12 dp, and the checkmark circles are very faint. | `phone/13-setup-sheet-dark.png`, `phone/13-setup-sheet-light.png` |
| P12 | Call-details sheet is see-through (the keypad and recents show through the panel, text is hard to read) and its actions are text links ("Delete call history" and the rest) with no 44 dp target. Actions become a button group (2.16) and a "..." popover (2.15), on the `thick` material. | `phone/09-call-details-dark.png`, `phone/09-call-details-light.png` |

### Contacts

| # | Problem | Screen |
|---|---------|--------|
| C1 | Header has "Select" and "+" side by side, and "Select" is a text pill about the size of the title cap height, which feels unbalanced. Search field and "Set up my card" are different widths and corner radii. | `contacts/01-list-dark.png`, `contacts/01-list-light.png` |
| C2 | List: the avatar is 36 to 40 dp with one text line, rows are about 52 dp, the alphabet index is tiny and overlaps the trailing edge, and the last rows hide under the tab bar. | `contacts/01-list-dark.png`, `contacts/01-list-dark-small.png`, `contacts/02-list-search-dark.png` |
| C3 | Search results: no result count or section header, selected row and matching text have no emphasis. | `contacts/02-list-search-dark.png`, `contacts/02-list-search-light.png` |
| C4 | Favorites: the "Upcoming" card, "See all" link and the plain list below have three different paddings and the wish pill is cramped. | `contacts/03-favorites-dark.png`, `contacts/03-favorites-light.png` |
| C5 | Groups: the row subtitle ("6 contacts - On this phone") is 12 dp and faint, and rows are shorter than the list rows. | `contacts/04-groups-dark.png`, `contacts/04-groups-light.png` |
| C6 | Detail: action circles are small with 10 dp labels, field cards have a different radius than the page cards, and the content runs under the bar. | `contacts/05-detail-dark.png`, `contacts/05-detail-light.png`, `contacts/07-me-card-dark.png` |
| C7 | Editor: the fields are stacked tightly with no labels visible while typing, and the avatar and "Add photo" are small. | `contacts/06-editor-dark.png`, `contacts/06-editor-light.png` |
| C8 | Birthdays: the date column and the name column do not align across rows, and the "Wish" pill is oversized against the 12 dp caption. | `contacts/08-birthdays-dark.png`, `contacts/08-birthdays-light.png` |
| C9 | Dupes and Trash: tiny text, no empty-state hierarchy ("Trash Is Empty" is a bare line in the middle). | `contacts/09-dupes-dark.png`, `contacts/10-trash-empty-dark.png`, `contacts/10-trash-empty-light.png` |
| C10 | Select mode: the selection check circles are small and faint (under 24 dp), and the action bar floats over the list with no inset. | `contacts/11-select-mode-dark.png`, `contacts/11-select-mode-light.png` |
| C11 | QR sheet: grabber missing or faint, QR card margins differ from other sheets. | `contacts/12-qr-sheet-dark.png`, `contacts/12-qr-sheet-light.png` |
| C12 | Contact detail: a field's "..." opens a bottom sheet for a three-item action list instead of a popover, and the WhatsApp connect row at the bottom of that screen is clipped by the card edge. | `contacts/05-detail-dark.png`, `contacts/05-detail-light.png` |
| C13 | Settings: same tiny captions and low-contrast groups as the other apps. | `contacts/13-settings-dark.png`, `contacts/13-settings-light.png` |

### Stops

| # | Problem | Screen |
|---|---------|--------|
| S1 | Dark theme: the olive backdrop with grey cards gives low contrast, and the grey buttons ("Start", "Open") read as disabled. | `stops/01-trip-idle-dark.png`, `stops/06-saved-list-dark.png`, `stops/11-settings-dark.png` |
| S2 | Trip: the map buttons (the four circles at the right edge) are about 30 dp with unreadable labels ("Ruler", "Map", "Me"), under the 44 dp minimum. | `stops/01-trip-idle-dark.png`, `stops/02-trip-a-set-dark.png` |
| S3 | Trip: the A and B point cards run under the tab bar, and the "Saved stops, recent trips, links" card has a faint "Open" label. | `stops/02-trip-a-set-dark.png`, `stops/03-trip-a-b-set-dark.png` |
| S4 | Trip action row ("Clear", "Swap", "Start") has three different pill widths and heights, and the helper text under it is about 11 dp. | `stops/03-trip-a-b-set-dark.png`, `stops/03-trip-a-b-set-light.png` |
| S5 | Running screen: the "Copy status" and "Share status" pills and the "Stop" button are close together and low contrast. | `stops/04-trip-running-dark.png`, `stops/04-trip-running-light.png` |
| S6 | Saved list: the header buttons ("Export GPX", "Export JSON", "Import") are tight pills, the search field and "Sort" share a row with different heights, and row subtitles are about 11 dp. | `stops/06-saved-list-dark.png`, `stops/06-saved-list-light.png` |
| S7 | Saved stop sheet: the grabber is faint, actions are 40 dp tall and not separated from the title. | `stops/07-saved-stop-sheet-dark.png`, `stops/07-saved-stop-sheet-light.png` |
| S8 | History: statistics rows and trip rows use different paddings, and the trailing status text ("Arrived", "Cancelled") is faint. | `stops/08-history-dark.png`, `stops/08-history-light.png` |
| S9 | Map options and Pick sheets: the segmented control ("Auto / Light / Dark") is low contrast and the search field is cut at the right edge. | `stops/09-map-options-dark.png`, `stops/09-map-options-light.png`, `stops/10-pick-dark.png`, `stops/10-pick-light.png` |
| S10 | Settings: captions below 12 dp, the right-hand values ("On", "5 min") faint, and the last rows under the tab bar. | `stops/11-settings-dark.png`, `stops/11-settings-light.png` |
| S11 | Alarm screen: fine hierarchy but the secondary line ("Now on the right side") is faint on the red wash in light. | `stops/05-alarm-ringing-dark.png`, `stops/05-alarm-ringing-light.png` |
| S12 | QR sheet: same as C11. | `stops/12-qr-sheet-dark.png`, `stops/12-qr-sheet-light.png` |
| S13 | Saved list: tapping a row expands it in place and inserts a wrapping row of about 12 text pills (Up, Down, Show on map, Open in maps, Start, Share, Copy as, QR, Home screen, Rename, Delete, colour) into the list, pushing every row below it down. `apps/stops/src/saved_ui.rs` (`expanded`). | `stops/06-saved-list-dark.png`, `stops/07-saved-stop-sheet-dark.png` |
| S14 | Saved list header is a wall of buttons ("Export GPX", "Export JSON", "Import", "Copy list", "Sort: ...") that wraps over two rows. One "..." popover holds import/export/copy; Sort is a popover too. | `stops/06-saved-list-dark.png`, `stops/06-saved-list-light.png` |

---

## Part 2. The system

### 2.1 Grid and spacing

Base unit 4 dp. Every size, padding, gap and margin is a multiple of 4 dp, except hairlines
and the 2 dp rings (listed below).

| Token | dp | Use |
|-------|----|-----|
| `space::XS` | 4 | icon to label, badge padding |
| `space::S` | 8 | gap between buttons and chips, tab bar to screen edge, content top below safe inset |
| `space::M` | 12 | row padding, avatar to text gap, chip padding |
| `space::L` | 16 | screen margin, card padding, section gap |
| `space::XL` | 20 | large card padding |
| `space::XXL` | 24 | gap above a section header |
| `space::XXXL` | 32 | gap between page blocks, empty state spacing |

Screen margin is 16 dp on both sides, on every screen. Elements that scroll horizontally
(chip rows) start at the margin and scroll through it.

### 2.2 Typography

Roles map onto `liquid_glass_kit::tokens::typography` (size / line height / weight, all dp).
Nothing smaller than 11 dp is allowed; body copy is never below 13 dp.

| Role | Kit token | Size / line | Weight | Use |
|------|-----------|-------------|--------|-----|
| Large title | `LARGE_TITLE` | 34 / 41 | 800 | page header |
| Title | `TITLE2` | 22 / 28 | 700 | sheet titles, detail-screen titles |
| Title 3 | `TITLE3` | 20 / 25 | 700 | empty-state title, big card titles |
| Headline | `HEADLINE` | 16 / 21 | 600 | row title, button label |
| Body | `BODY` | 16 / 22 | 400 | message text, field text |
| Subhead | `SUBHEADLINE` | 15 / 20 | 400 | row subtitle (preview), secondary body |
| Footnote | `FOOTNOTE` | 13 / 18 | 400 (600 for section headers) | row time, section header, helper text |
| Caption | `CAPTION` | 12 / 16 | 400 (600 for badges) | chip label, small badges |
| Caption 2 | `CAPTION2` | 11 / 13 | 600 | count badges only |

`TITLE` (28 / 34) is not used by the system. A collapsing large title is a later step and would shrink to `TITLE2`.

### 2.3 Safe area and the floating tab bar

Let `safe` be the window's system insets (top = status bar or cutout, bottom = gesture
area). The shots simulate `safe.top = 24` and `safe.bottom = 16`.

* Content top: `safe.top + 8`.
* Tab bar: height 56, centred horizontally, bottom edge at `safe.bottom + 8` from the
  window bottom. Inner pad 4. Each tab is 64 wide. The bar is therefore
  `64 * n + 8` wide (200 dp for 3 tabs, 264 dp for 4).
* Puck: sits inside the bar, so its rectangle is clamped to `[4, bar_w - 4]` horizontally
  and `[4, 56 - 4]` vertically, even at press scale 1.2 and stretch 1.3. Its centre is
  `4 + (index + 0.5) * 64`.
* Bar glass: `GlassSpec::chrome(theme)` with only `blur`, `tint` changed: blur 12 px
  (chrome default is 2 px, which left the row under the bar readable) and tint =
  `colors.background` at alpha 0.72 in light, 0.60 in dark (the skill's tab bar recipe
  gives no tint values, so the owner-brief numbers are used). The puck keeps the plain
  chrome spec so it stays crisp. A unit test in `tab_bar.rs` checks that at rest, with 3
  and 4 tabs, the puck centre equals the icon centre within 0.5 dp.
* Content bottom inset for every scrollable view: `safe.bottom + 8 + 56 + 16 + keyboard`
  (= `safe.bottom + 80 + keyboard`). `keyboard` is the IME height not already consumed
  by the screen. There is exactly one function for this
  (`rosty_ui::layout::content_bottom_inset`) and a view never writes its own number.
* Views without a tab bar (conversation, editor, sheets) use `safe.bottom + 8 + keyboard`.

### 2.4 Touch targets

Every tappable element has a hit box of at least 44 x 44 dp. Visual size may be smaller
(a 40 dp button, a 32 dp chip) but the hit box is padded to 44 and neighbouring hit boxes
never overlap. Gap between hit boxes is at least 0.

### 2.5 List row anatomy

```
 x=0     16               64  76                       (w-16-44)  w-16
 |  16    |  48 avatar  | 12 |  text column (flex)  | 8 | trailing column (min 44) |  16
 +--------+-------------+----+----------------------+---+--------------------------+
 pad 12   +-------------+    Title        (Headline)       Time (Footnote, right)
          |   avatar    |    Preview ......(Subhead)       Badge (20 dp min, right)
          |  [16 src]   |    [below slot: indented to 76]
 pad 12   +-------------+
 ----------------------- 1 px separator, starts at x = 76, ends at the right edge
```

* Margin 16, avatar 48, gap 12, so the text inset is `16 + 48 + 12 = 76` dp.
* Min row height 72 (48 avatar + 2 x 12 padding). Rows with a `below` slot (OTP chip)
  grow; the slot starts at x = 76.
* Line 1: title (Headline, one line, ellipsis) and time (Footnote, secondary colour,
  right aligned, never accent coloured). Line 2: preview (Subhead, secondary colour,
  one line) and badge. Both lines are vertically centred in the 48 dp avatar height.
* Trailing column: min width 44, right aligned to the 16 dp margin, width is the max of
  the time and the badge so the time and badge of every row end at the same x. Gap from
  the text column is 8.
* Unread badge: 20 dp high, min width 20, 6 dp horizontal padding, Caption 600, solid
  accent fill with white text (see 2.12 for the fill colour), fully rounded. Muted chats
  use a grey fill. Counts above 999 show as "999+".
* Unread rows set the title to weight 700 and the time to the label colour.
* Separator: 1 physical px (0.5 dp at 2x), `separator` colour, starting at 76 dp and ending
  at the right screen edge. The last row has none.
* Title accessories (muted, pinned): 14 dp icons after the title, 4 dp gap.
* Rows that are not chats (contacts, groups, saved stops) use the same anatomy with a
  36 to 48 dp leading element only if they have an avatar; contacts use 48 too.

### 2.6 Source indicator

No pill per row. The channel is a 16 dp circular badge at the avatar's bottom-right,
overlapping by 4 dp (centre at avatar corner minus 4), with a 2 dp ring in the page
background colour and a 10 dp glyph (WhatsApp green with a phone glyph, SMS blue with a
message glyph). A contact that has both gets two badges, 6 dp overlap. The channel name
is only spelled out in the conversation header and as a 12 dp icon in the meta line of a
search result.

### 2.7 Avatar stack

The stack lives in the same fixed 48 dp leading slot as every other avatar, so the text
column always starts at 76 dp (`row::text_inset()` = `MARGIN + AVATAR + space::M`, unit
tested for avatar, stack and icon tile). `geom::stack_fit(n, slot)` returns the disc size
and step so that `n` discs ("+k" counts as a disc, `STACK_MAX` = 3) fit exactly in the slot
with a minimum disc of 24 dp: 3 discs in 48 dp are 24 + 12 + 12 (size 24, step 12). The
stack can never reach the text. More than 3 entries show a "+k" disc as the last element
(Caption2, 11 dp, weight 600). `row::avatar_stack` takes the `slot`, not size and overlap.

### 2.8 Page header

* Top: `safe.top + 8`, then a row of 48 dp.
* Large title at the left margin (Large title role), vertically centred with the action
  buttons.
* Actions: at most 2, 40 dp circular glass buttons with a 22 dp icon, each inside a 44 dp
  hit box, 4 dp gap between hit boxes (so 8 dp between visuals), the rightmost hit box ends
  at the margin minus 2 dp so its visual ends on the 16 dp margin. Anything beyond two goes
  into a "more" menu. A subtitle (Footnote, secondary) may sit under the title.
* Bottom gap to the first content: 8 dp (12 dp if the first element is a chip row).
* Detail screens use a 44 dp back button on the left and the title at Title 2.

### 2.9 Filter chips

* One row, horizontal scroll, no wrapping. Row height 44 (the hit box); the chip visual is
  32 dp high, centred in it.
* Chip: horizontal padding 12, label Caption-to-Subhead 14/18 w600, 8 dp gap between chips.
  Row padding left and right is 16 and scrolls with content.
* Count: separate badge inside the chip, 18 dp high, min 18 wide, Caption 2, 4 dp left of
  the label, counts over 999 show "999+". The count is secondary information: it uses a
  15% label fill when unselected and a 25% white fill when selected. Labels never carry
  the number, the accessibility label is "SMS, 277".
* Selected: solid accent fill (`accent_solid`, see 2.12) with white text. Unselected:
  `fill` colour with label text.
* A chip never grows past 160 dp; long labels ellipsise.

### 2.10 Section header, empty state, sheets, dialogs

**Section header.** Footnote 600, secondary label colour, no uppercase, left margin 16,
24 above and 8 below (12 above when it is the first element). Height is at least 44 with
the padding counted.

**Empty state.** Centred in the free area (above the bottom inset), max width 320:
48 dp icon in secondary colour, 16 gap, Title 3, 8 gap, Subhead in secondary colour
(centred, max 3 lines), 24 gap, optional primary action (glass pill, 44 dp high, 24 dp
horizontal padding).

**Sheets.** Top radius 38, grabber 36 x 5 dp at 8 dp from the top, 16 dp side margins,
title Title 2, 16 dp below the grabber area, content bottom padding `safe.bottom + 16`,
actions 50 dp high with a 12 dp gap and 12 dp radius, destructive actions use the danger
colour, are never the filled primary, and are separated by 16 dp. Max height is 85% of
the window.

**Dialogs.** Width `min(window - 2 * 32, 320)`, radius 26, padding 20, title Headline
centred, message Subhead in secondary colour, buttons 50 dp high stacked or side by side,
a 1 px separator above the button row. Scrim 40% black.

**Grouped cards.** Radius 20 (`CARD`), 16 padding, rows 52 dp high minimum, 16 dp inset
separators; group label is a section header, group footnote is Footnote secondary with
8 dp above.

### 2.11 Spam row decision

The Spam folder is a quiet row: a 48 dp neutral tile (secondary fill with a 24 dp
shield icon in secondary label colour), title "Spam" in Headline, subtitle
"223 conversations" in Subhead, and a trailing count badge in grey. It is shown only
while the folder has unread items, or when the "Spam" filter is selected from the chip
row; otherwise it is reachable from the compose/more menu. It sits directly below the
chip row and above the chats, so it never pushes the first chat off the screen by more
than 72 dp.

### 2.12 Colour roles and contrast

Text on its background must be at least 4.5:1 (large titles at least 3:1). Measured on
the real kit values with the WCAG relative-luminance formula:

| Role | Light | Dark |
|------|-------|------|
| Label | `#000000` on `#FFFFFF` 21.0, on `#F2F2F7` 18.8, on wash peak `#E6F2FF` 18.5 | `#FFFFFF` on `#000000` 21.0, on `#1C1C1E` 17.0, on wash peak `#011224` 18.8 |
| Secondary label (preview, time, captions) | kit `3C3C43` raised from 60 % to 82 % alpha: `#5F5F65` on white 6.33, `#5D5D63` on `#F2F2F7` 5.88, `#5B5D65` on wash peak 5.80 | kit `EBEBF5` 70 %: `#A5A5AC` on black 8.57, `#ADADB5` on `#1C1C1E` 7.66, `#A5AAB7` on wash peak 8.13 |
| Accent text and links (`theme::accent_text`) | `#0069DB` on white 5.19, on `#F2F2F7` 4.65, on wash peak 4.56 | kit `#0A84FF` unchanged: on black 5.76, on `#1C1C1E` 4.66, on wash peak 5.16 |
| Chip label, unselected | `#000000` on chip fill `#E4E4E6` 16.53 (over wash `#D0D9E6` 14.77) | `#FFFFFF` on `#2B2B2E` 14.06 (over wash `#2C3745` 12.05) |
| Chip count badge, unselected | `#3C3C43` on `#DDDDDF` 8.07 (over wash 7.23) | `#EBEBF5` on `#323235` 10.79 (over wash 9.24) |
| Chip label, selected (accent fill) | `#FFFFFF` on `#006EE6` 4.80 | `#FFFFFF` on `#0071E3` 4.69 |
| Chip count badge, selected | `#FFFFFF` on `#0056B4` 7.04 | `#FFFFFF` on `#0058B1` 6.91 |
| Tertiary label | icons only, never text: alpha 0.62 gives at least 3:1 | alpha 0.55 gives at least 3:1 |
| Success, danger, warning text | `#1E7A34`, `#D70015`, `#B25000` | `#30D158`, `#FF453A`, `#FF9F0A` |
| Separator | kit separator, decorative | kit separator, decorative |

The ratios above are the output of the unit test `theme::tests::text_roles_reach_4_5_on_every_surface`,
which checks every text role against every surface it sits on (`background`,
`grouped_background`, `secondary_background`, the backdrop wash at its peak, the chip
fills composited over the wash) in both themes, blending alpha first, and fails below 4.5.
The shot tests assert the same on pixels with `color::contrast_in` (preview, time, chip
count and Spam badge rects in `messages/01-inbox-*`).

Rules that follow:

1. Secondary text in light mode uses the kit colour at 82 % alpha (about `#5F5F65` on white),
   not the translucent 60 % kit value. The change is made in `rosty_ui::theme::colors`, not
   by apps.
2. A solid accent fill with white text uses `accent_solid`, never the plain accent. Accent as text uses
   `theme::accent_text(theme)` (the accent adjusted with `geom::ensure_contrast`, which keeps
   the hue and moves lightness in 1 % steps until 4.5:1); the plain accent stays for icons
   and fills.
3. Colour is restrained: one accent, grey for secondary things. Green and orange are for
   state (answer, warning), never decoration. An avatar's hue comes from `hue_pair`.
4. Tinted pills at 22% opacity are no longer used for selected states.

### 2.12a Avatar initials

`geom::initials_size(avatar) = (avatar * 0.36).round()`: 17 dp at 48, 14 dp at 40, 10 dp
at 28, weight 600 (not Headline bold). `rosty_core::avatar` takes at most 2 graphemes and
keeps Turkish dotted capitals ("İG", "Şİ"). The source badge centre sits on the avatar rim
at 45 degrees (`geom::source_badge_offset`, at least `avatar / 2 * 0.95` from the avatar
centre), so two-letter initials keep clear of it.

### 2.12b Backdrop wash

`components::backdrop` draws a vertical (180 degree) accent wash over the top
`content_top + 200` dp only (`wash_height()`), in three stops: peak, peak / 3, 0 (two
stacked gradient divs, because the gradient supports two stops). Peak alpha is 0.14 in dark
and 0.10 in light (`theme::wash_alpha`). Below the wash the page is the plain background.
The old 160 degree wash at 0.28 showed a diagonal band; the shot test asserts that column
x = 8 px never steps by more than 2 levels between neighbouring rows
(`color::max_vertical_step`).

### 2.12c Tab bar glass

See 2.3: bar blur 12 px, tint = background at 0.72 (light) / 0.60 (dark), puck on the plain
chrome spec. The row behind the bar is blurred past reading; icons and puck stay crisp.

### 2.12d Colour pipeline of the shots

`gpui_wgpu`'s offscreen target is `Rgba8UnormSrgb` while GPUI already writes sRGB-encoded
values, so the raw readback was encoded twice and far too light (accent `#0A84FF` read as
(56,190,255)). `WgpuHeadless` now decodes the readback once with an sRGB-to-linear table on
R, G and B (`shots/color.rs`, `srgb_decode_lut`). Shots match the device colours, so contrast
can be measured on them. Shots made before that fix are too light and must not be compared
with new ones; this is why all four baselines were refreshed.

### 2.15 Menus, popovers and confirms

**Rule: a tap never inserts controls into list or page content.** Rows do not grow
buttons, pill rows do not appear under a title, and a confirmation is never inline text in
a list. Use exactly one of these.

| Kind | Use for | Anchor |
|------|---------|--------|
| Popover menu | Up to 8 short actions about one element: a row long-press, a "..." button, a header "more" button | The element, or the press point |
| Sheet | Rich content (details, forms, QR, pickers) or more than 8 actions | Bottom, with grabber |
| Confirm | A destructive confirmation | Inside the same popover |
| Submenu | A choice list under one item ("Mute for ...") | Inside the same popover |

**Geometry (dp).**

- Width = `clamp(longest label + 16 + 20 + 12 + 16, 220, 280)`, never wider than the
  viewport minus 2 x 16.
- Rows are 44 high. The icon is leading: 20 dp at x 16, the label at x 48, the same icon
  column as `ListRow`. Destructive rows use the red role for icon and label.
- Groups are split by an 8 dp band in `separator` colour at 0.5 alpha. Items inside a group
  are split by a 0.5 dp hairline inset 48. 6 dp padding above the first and below the last row.
- Corner radius 14. Height = 44 x items + 8 x (groups - 1) + 2 x 6.
- The menu sits 8 dp from the anchor, below it when it fits, otherwise flipped above.
  Horizontally it is right-aligned to the anchor when the anchor is in the right half of
  the viewport, left-aligned otherwise, and clamped to the 16 dp margins. A zero-size anchor
  (a long-press point) uses the same rules.
- Limits: top = `safe.top + 8`, bottom = `viewport - content_bottom_inset()`, so a menu never
  covers the tab bar. If neither side fits, the menu caps its height to the larger side and
  scrolls.
- Submenu and confirm pages render inside the popover. A submenu pushes with a 44 dp
  "< Mute" back row and slides 24 dp horizontally, so the popover does not jump. A confirm
  page is a title line, the red action and Cancel.

```
 anchor (header "..." button)
              [ ... ]
   gap 8      +--------------------------+  radius 14, thick glass
              | 6                        |
              | (i)   Contact info       |  44 dp row: icon x16 (20 dp), label x48
              |       ------------------ |  0.5 dp hairline, inset 48
              | (*)   Starred messages   |
              | ======================== |  8 dp group band
              | (x)   Mute for        >  |  submenu: pushes inside the popover
              |       ------------------ |
              | (t)   Delete chat        |  red role
              | 6                        |
              +--------------------------+
   16 dp margin                          16 dp margin
   ---- bottom limit = viewport - content_bottom_inset() (tab bar stays free) ----
```

**Material.** Menu, sheet and action sheet use `GlassSpec::thick`: the `sheet` optics, blur
24, tint = `background` at 0.94 (dark) / 0.92 (light). Content behind is no longer
readable through the panel (X10). The scrim behind a popover is transparent but catches taps
(tap outside dismisses). The scrim behind a sheet keeps its current alpha.

#### 2.15a Inventory

Built by grepping `menu_card`, `expanded`, `confirm_delete`, `_choices`, `glass_pill(` and
`open_field_sheet` in `apps/`. "menu_card" is the Messages bottom card (`menu_item` rows
under a title); every caller moves to the popover or sheet. Line numbers are at the time of
writing. Rows whose Target starts with **Done.** are migrated (Messages row menu and bell,
Stops Saved); all others are left to the per-app units. The per-app units work from this table. `glass_pill(` sites that are plain toolbar
buttons (Select, Cancel, Done) are covered by 2.16 and are not listed one by one except where
they act as an action list.

| Site (file:line) | Behaviour today | Target | Unit |
|------------------|-----------------|--------|------|
| `apps/messages/src/main.rs:3768` `menu_card` "row-menu" | Inbox row long-press opens a long bottom card of actions (M13, M14), with the Mute lengths swapped into the same card (`mute_choices`, main.rs:1901, 3583) | **Done.** Popover at the press point with groups; "Mute for" is a submenu; Delete is a confirm page | messages |
| `apps/messages/src/main.rs:1752` `menu_card` "mute-menu" | Separate bottom card for "Mute for" lengths | **Done.** Submenu page inside the row popover | messages |
| `apps/messages/src/main.rs:3266` `menu_card` "bulk-mute-menu" | Select mode, "Mute for" bottom card | Popover anchored to the bulk bar "more" button, submenu page | messages |
| `apps/messages/src/main.rs:3286` `menu_card` "bulk-delete-menu" | Select mode delete confirm in a bottom card | Confirm page inside the popover (`confirm_delete_thread`, main.rs:2634) | messages |
| `apps/messages/src/main.rs:3528` `menu_card` "channel-pick" | Choosing WhatsApp or SMS for a recipient in a bottom card | Popover anchored to the recipient row (2 items) | messages |
| `apps/messages/src/conversation.rs:1786` `menu_card` "starred-sheet" | Starred messages list in a menu card | Sheet (rich content) | messages |
| `apps/messages/src/conversation.rs:4849` `menu_card` "select-delete-menu" | Delete selected messages confirm as a second card | Confirm page inside the select-bar popover | messages |
| `apps/messages/src/conversation.rs:4903` `menu_card` "delete-menu" | "Delete message?" as a bottom card | Confirm page inside the message popover | messages |
| `apps/messages/src/conversation.rs:4535-4542` `header_choices`, `header_sheet` | Header "more" opens a copy-choices sheet | Popover anchored to the header "more" button | messages |
| `apps/messages/src/conversation.rs:5043-5048` `strip_expanded` | Schedule strip grows in place when tapped | Sheet listing all scheduled items | messages |
| `apps/messages/src/conversation.rs:4968`, `5114`, `5218`, `5359` `glass_pill(` | Header chips (channel badge, mute, more) as text pills (M12) | Icon buttons (2.16 Small) plus a header "more" popover | messages |
| `apps/messages/src/sms_conversation.rs:2337` `menu_card` "sms-delete-menu" | Single message delete confirm in a card | Confirm page inside the message popover | messages |
| `apps/messages/src/sms_conversation.rs:2433` `menu_card` "sms-select-delete-menu" | Select-mode delete confirm in a card | Confirm page inside the select-bar popover | messages |
| `apps/messages/src/sms_conversation.rs:2590` `menu_card` "sms-starred-sheet" | Starred messages in a menu card | Sheet | messages |
| `apps/messages/src/sms_conversation.rs:1548` `confirm_delete` and `2325` | Thread delete confirm as a button inside the page | Confirm page inside the header "more" popover | messages |
| `apps/messages/src/sms_conversation.rs:2926-3227` about 25 `glass_pill(` | Tapping a bubble inserts a wrapping row of pills (Copy, Share, Forward, Select text, Remind me, Info, links, maps, calendar, OTP) below it | Popover anchored to the bubble: actions grouped (Reply / Copy / Forward, then link actions, then Delete as red role) | messages |
| `apps/messages/src/sms_conversation.rs:2608` `header_choices` | Header copy choices sheet | Popover on the header "more" button | messages |
| `apps/messages/src/sms_conversation.rs:3404-3409` `strip_expanded` | Schedule strip grows in place | Sheet | messages |
| `apps/messages/src/remind_ui.rs:176`, `210` `menu_card` "remind-sheet" | "Remind me" times (and "Keep it" for an existing one) in a bottom card | Submenu page of the bubble popover for 4 presets; Sheet for the custom date/time picker | messages |
| `apps/messages/src/date_jump_ui.rs:173` `menu_card` "date-sheet" | "Jump to date" picker in a bottom card with Cancel | Sheet | messages |
| `apps/messages/src/info_ui.rs:290-306` `choices`, `glass_pill(` | Copy choices as a column of pills with a Close pill | Popover (up to 8 items), no Close row | messages |
| `apps/messages/src/settings_ui.rs:838-842` "Reset"/"Cancel" pills | Inline reset confirm | Confirm page in a popover anchored to the Reset button | messages |
| `apps/phone/src/history_ui.rs:145`, `235` `confirm_delete`, `confirm_delete_sheet` | Call history delete confirm in a bottom sheet (callers: `recents.rs:1217`, `settings_ui.rs:1163`, `prune_ui.rs:84`) | Confirm page inside the popover of the Recents "more" button; the settings and prune callers stay a sheet with 2.16 buttons | phone |
| `apps/phone/src/recents.rs:1536`, `3429` `glass_pill(` | Select-mode header actions and per-row text pills | Header buttons (2.16 Small); row actions in a long-press popover | phone |
| `apps/phone/src/person_ui.rs:61` `reply_choices` | Quick reply list in a sheet (P12 family, call-details transparency) | Popover from the "Message" action (up to 8 replies) | phone |
| `apps/phone/src/keypad.rs:870`, `1152`, `1977` `glass_pill(` | Suggestion actions, WhatsApp and Paste pills near the number field | 2.16 Small tinted buttons, or a "..." popover for more than 3 | phone |
| `apps/stops/src/saved_ui.rs:326`, `447`, `465` `expanded` | Tapping a saved stop expands the row and inserts about 12 pills into the list (S13) | **Done.** Row tap opens the stop sheet; the actions move into a "..." popover on the row (Share, Copy as, QR, Home screen, Rename, colour; Delete as a confirm page) | stops |
| `apps/stops/src/saved_ui.rs:327`, `475`, `596`, `619` `confirm_delete`, "Cancel" pill | Delete arms in place ("Tap again") with a Cancel pill appended to the row | **Done.** Confirm page inside the popover | stops |
| `apps/stops/src/saved_ui.rs:361-387` "Export GPX", "Export JSON", "Import", "Copy list" | Header button wall over two rows (S14) | **Done.** One "..." header button with a popover (2 groups: Import / Export, then Copy list) | stops |
| `apps/stops/src/saved_ui.rs:415` `glass_pill(` "Sort: ..." | Pill that cycles the sort order | **Done.** Popover with the sort choices and a check mark on the current one | stops |
| `apps/stops/src/saved_ui.rs:977-982`, `1083-1088` "Replace everything", "Add n" | Import confirm as two pills in a card | Sheet with 2.16 Large and Gray buttons | stops |
| `apps/stops/src/settings_ui.rs:1077-1128` history row pills | Start again, Save as stop, Use, Share, Copy, Delete as pills inside the history row | Long-press popover on the trip row; Delete as a confirm page | stops |
| `apps/stops/src/settings_ui.rs:1160-1171`, `1210`, `1226-1233` | Clear history, "Show: ..." filter and Export CSV/GPX pills in a header | "Show" popover; Export in the header "..." popover | stops |
| `apps/stops/src/settings_ui.rs:1332` `expanded = None` | Resets the shared expanded state when leaving the screen | Removed with the expand pattern | stops |
| `apps/stops/src/qr_sheet.rs:142-148` Save, Share | Two pills at the bottom of the QR sheet | 2.16 Regular buttons in a row of equal widths | stops |
| `apps/contacts/src/detail.rs:359` `open_field_sheet` (callers at 1416-1719, 12 sites, press and "..." paths) | A field's "..." and its long-press open a bottom sheet for a 3-item action list (C12); `more_target` is the "..." path | Popover anchored to the "..." button or the press point (Copy, Share, Send message ...) | contacts |
| `apps/contacts/src/detail.rs:265`, `572` `share_choices` | Share choices in a sheet | Popover from the Share action (up to 8 items) | contacts |
| `apps/contacts/src/editor.rs:848` `photo_source_choices` | Photo source list (Take, Choose, Crop, Remove) as a sheet | Popover anchored to the avatar | contacts |
| `apps/contacts/src/trash.rs:385-535`, `select.rs:528-583`, `cleanup.rs:252-410` `glass_pill(` | Select mode and action bars as a row of text pills (C10) | 2.16 buttons; actions beyond 3 go in a "..." popover; delete is a confirm page | contacts |
| `apps/contacts/src/main.rs:1702-1922` `glass_pill(` | Permission, empty-state and header text pills (Select, Edit, Done, Create Contact) | 2.16 buttons and `EmptyState` actions | contacts |
| `apps/contacts/src/ui.rs:253` `glass_pill(` | Shared contacts pill helper | Replaced by `rosty_ui::button`; delete the helper | contacts |

### 2.16 Buttons

One set in `rosty_ui::button`. Text pills built with `glass_pill(` and loose text links
are replaced by it; `glass_pill` stays only as the chrome of floating controls (header
circles, tab bar).

**Styles.**

| Style | Fill | Ink | Use |
|-------|------|-----|-----|
| Filled | accent | `readable_on(accent)` | The one primary action of a screen or sheet |
| Tinted | accent at 0.16 alpha | `accent_text` | Secondary actions next to a primary |
| Gray | `secondary_background` | `label` | Neutral actions, Cancel |
| Plain | none | `accent_text` | Low-emphasis actions (Skip, See all) |

`Destructive` is a role, not a style: it swaps accent for the red colour in any style, so
"Delete" is Filled+Destructive in a confirm and Plain+Destructive in a list footer.

**Sizes.**

| Size | Height | Radius | Type |
|------|--------|--------|------|
| Large | 50 | 14 | Headline |
| Regular | 44 | 12 | Body, weight 600 |
| Small | 32 visual | full | Subheadline, weight 600 |

Small keeps a 44 dp hit area (2.4): the visual 32 dp pill sits inside a 44 dp tall tap
target. Content is an optional 18 dp icon, a gap of 8, then the label, centred.
`full_width()` makes the button fill its parent.

**Groups.** A row of buttons uses equal widths and a gap of 8. At most 3 secondary actions
are ever shown as buttons; beyond that they go in a "..." popover (2.15). A disabled
button drops to 0.4 opacity, keeps its size and does not take taps. Contrast of every ink on
its fill is at least 4.5:1 in both themes (2.12).

### 2.13 Component checklist

| Component | Replaces | Defined by |
|-----------|----------|------------|
| `layout::space`, `layout::geom` | ad-hoc px values | 2.1, 2.3, 2.5, 2.7 |
| `PageHeader` | `large_title` plus per-app button rows | 2.8 |
| `ListRow` | `list_row`, `inbox::row_element` | 2.5 |
| `source_badge` | WhatsApp/SMS pills | 2.6 |
| `AvatarStack` | `status_ui::entry_avatars` | 2.7 |
| `filter_chip_row` | `ChatItem::Filters` wrapped chips | 2.9 |
| `section_header`, `empty_state` | per-app text | 2.10 |
| `layout::content_bottom_inset` | `content_bottom_inset` and `content_bottom_inset_with` | 2.3 |
| `Menu` popover (`rosty_ui::menu`, pure model and geometry in `menu/model.rs`) | `menu_card`, inline pill rows, `open_field_sheet` for short lists | 2.15 |
| `GlassSpec::thick` | see-through overlay material of sheets, menus and action sheets | 2.15 |
| `Button` (`rosty_ui::button`: Filled, Tinted, Gray, Plain, Destructive; Large, Regular, Small) | `glass_pill(` text pills, text links | 2.16 |

### 2.14 Migrated screens

| Screen | State | Shots |
|--------|-------|-------|
| Messages inbox (header, Status row, chips, Spam row, chat rows, end inset) | Done: `PageHeader`, `ListRow`, `avatar_stack` (48 dp slot), `filter_chip_row`, `source_badge`, `content_bottom_inset`, calm backdrop, frosted tab bar | `messages/01-inbox`, `02-unread-filter`, `03-inbox-empty`, `10-inbox-end` |
| Messages Status screen (stack row, header, sections) | Done: shares the 76 dp text column and `accent_text` | `messages/09-status` |
| Messages row menu (long-press popover with groups, Mute submenu, Delete confirm page, deduplicated for merged threads) and the header bell popover | Done: `Menu` on `thick` glass, anchored at the press point, tab bar stays free | `messages/11-row-menu`, `11-row-menu-mute`, `11-row-menu-delete` |
| Stops Saved (header "..." popover, row "..." popover, one-line search and sort row, rows never grow on tap) | Done: no pills are inserted into the list | `stops/06-saved-list`, `06-saved-row-menu`, `06-saved-more-menu`, `07-saved-stop-sheet` |
| Phone and Contacts sheets (call details, setup, QR) | Material only: `Sheet` uses `thick` glass, opaque enough to read; layouts unchanged | `phone/09-call-details`, `contacts/12-qr-sheet` |
| Messages other screens (conversation, composer, search, settings) | Left to the Messages per-app unit | |
| Phone (all screens) | Left to the Phone per-app unit | |
| Contacts (all screens) | Left to the Contacts per-app unit | |
| Stops (all screens) | Left to the Stops per-app unit | |

The GPUI baseline contact sheets (since deleted) were re-rendered after the colour-pipeline fix.
`messages.png` shows the Messages inbox on the system; Phone, Contacts and Stops are still
the per-app "before" layouts, now with correct colours. Verified in the final shots: the
Status row's title starts at 76 dp like every other row, chips sit on one scrolling row, the
source is a corner badge, the last row clears the tab bar (`10-inbox-end-*`), and the
header wash has no visible edge.
