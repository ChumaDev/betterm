# In-app icons

Status: draft 0.1. The set covers every symbol in the mockup sprite (the `<defs>` block of `docs/design/mockup.html`) plus the icons the mockup needs and does not draw. The files are in `apps/ui/src/icons/`. They pass `pnpm check:icons` in `apps/ui`. The app does not import them yet, and the mockup still draws its own sprite. Changing the mockup is a separate step.

## Grid and stroke

- Every icon has a `viewBox` of `0 0 24 24`, drawn on a 24 px grid.
- The stroke is 1.5 units, with round caps and round joins. The root element sets these once, so every shape inherits them.
- No fill. The one exception is `status-dot`, a filled circle drawn in `currentColor`.
- Color is `currentColor`. An icon takes the color of the text around it. The set carries no color of its own.
- Keep drawings inside a 2 to 22 square. Most glyphs sit in 3 to 21, which leaves room for the stroke.
- Sizes come from `docs/design/tokens.json` (`icon`): 20 px in dense UI (sidebar rows, toolbars) and 24 px for touch targets on phone. At 20 px the 1.5 stroke renders as 1.25 px. That is the weight the design asks for in dense UI.

Every file has this root element. Shapes go inside it, one element per line:

```xml
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
```

## Naming

- The file name is the icon name: lowercase, words joined by hyphens, `.svg` extension. The name is also the key in `index.ts`.
- Name objects with nouns (`folder`, `key`). Name actions with a verb only when no noun fits (`upload`, `download`, `reconnect`).
- Arrows take a direction suffix (`arrow-up`). State variants take a state suffix (`status-dot-offline`).
- Where the mockup has a meaning for a symbol, the name follows it. Renamed symbols: `i-x` is `close`, `i-server` is `host`, `i-forward` is `port-forward`, `i-refresh` is `reconnect`, `i-file` is `sftp`.

## Icon list

Source is the mockup `<symbol>` id, or "new" for an icon the sprite does not define. "Mockup use" describes where the mockup draws the icon. The line numbers refer to `docs/design/mockup.html`.

| Name | Source | Mockup use |
|---|---|---|
| `activity` | `i-activity` | Phone state line, latency ("24 ms") |
| `alert` | `i-alert` | Defined in the sprite, not drawn |
| `arrow-down` | `i-arrow-down` | Phone accessory row, Down key |
| `arrow-left` | `i-arrow-left` | Phone accessory row, Left key |
| `arrow-right` | `i-arrow-right` | Phone accessory row, Right key |
| `arrow-up` | `i-arrow-up` | Phone accessory row, Up key |
| `bolt` | `i-bolt` | Quick connect entry (v0.2) |
| `check` | `i-check` | Defined in the sprite, not drawn |
| `chevron-down` | `i-chevron-down` | Expanded group rows in the sidebar |
| `chevron-right` | `i-chevron-right` | Collapsed group rows in the sidebar |
| `clock` | `i-clock` | Phone state line, session time |
| `close` | `i-x` | Session tab close buttons |
| `command` | `i-command` | Defined in the sprite, not drawn |
| `copy` | new | Not drawn. Copy buttons for fingerprints and the recovery code (DESIGN 5.7, 5.2) |
| `download` | new | Not drawn. Download direction in the transfer list (DESIGN 5.10) |
| `folder` | `i-folder` | Group icon, folder rows in the SFTP table |
| `host` | `i-server` | Phone Hosts tab |
| `key` | `i-key` | Keychain nav item, phone Keys tab |
| `known-hosts` | new | Known hosts nav item. The mockup uses `shield` there; see Deviations |
| `lock` | `i-lock` | Vault state in the sidebar |
| `menu` | `i-menu` | Phone header, session list button |
| `more` | `i-more` | Phone header, More actions button |
| `panel-right` | `i-panel-right` | SFTP panel toggle in the terminal toolbar |
| `plus` | `i-plus` | New host and other add actions |
| `port-forward` | `i-forward` | Port forwarding nav item (v0.2) |
| `reconnect` | `i-refresh` | Refresh button in the SFTP header, and the phone refresh button |
| `search` | `i-search` | Sidebar search, palette, SFTP filter |
| `settings` | `i-settings` | Settings nav item, phone Settings tab |
| `sftp` | `i-file` | Phone SFTP button, and file rows in the SFTP table |
| `shield` | `i-shield` | Shield with a check. Trust and verification states |
| `snippet` | `i-snippet` | Snippets nav item (v0.2), terminal toolbar, palette group |
| `status-dot` | new | Connection state dot: success, info, warning, danger (DESIGN section 7, StatusDot) |
| `status-dot-offline` | new | Offline state, an outline in `text.muted` (DESIGN section 7, StatusDot) |
| `terminal` | `i-terminal` | Phone Sessions tab |
| `unlock` | new | Not drawn. Pair with `lock` for the vault state |
| `upload` | `i-upload`, `i-upload-cloud` | Upload button in the SFTP header, and the SFTP drop area |
| `x-circle` | `i-x-circle` | Disconnected session tab (DESIGN 5.9) |

## Deviations from the mockup

These are the places where the set differs from the sprite. The mockup itself is not changed in this step.

1. **Known hosts.** The mockup draws the Known hosts nav item with `i-shield`. The set gives that item its own glyph, `known-hosts`, a fingerprint, because section 5.13 of the design lists host key fingerprints. `shield` keeps the sprite's shield-with-check. Switching the mockup's nav item to `known-hosts` belongs to the change that updates the mockup.
2. **Dots.** The sprite draws dots with filled circles (`more`) or zero-length strokes (`host`, `alert`). The set has no fill, so each dot is a 1-unit stroke with round caps. At 72 px `more` reads as three short bars. At 20 px it reads as dots. If the dots look too weak in review at 20 px, a zero-length stroke with a round cap is the next option. It needs a check that allows it.
3. **Merged symbol.** `i-upload-cloud` has the same geometry as `i-upload`. It is one file, `upload`.
4. **Symbols not drawn.** `alert`, `check` and `command` are in the sprite but the mockup never draws them. They are kept so the set matches the sprite.
5. **New icons.** `copy`, `download`, `unlock`, `known-hosts`, `status-dot` and `status-dot-offline` are not in the sprite. They cover states and actions the design names in text.

## Checks

`pnpm check:icons` in `apps/ui` runs `scripts/check-icons.mjs`. It exits 1 and lists every problem when:

- the root `viewBox` is not `0 0 24 24`;
- the root does not set `fill="none"`, `stroke="currentColor"` and `stroke-width="1.5"`;
- any `stroke-width` is not `1.5`, or any `stroke` is not `none` or `currentColor`;
- any `fill` is not `none`. `status-dot` is the only exception, and its fill must be `currentColor`;
- the file holds a text, tspan, image, script, style, use, anchor, foreignObject or textPath element, a `style` or `href` attribute, an event handler attribute, or any element other than path, circle, rect, line, polyline, polygon or ellipse;
- the file holds more or fewer than one `<svg>` element;
- `index.ts` does not import each `.svg` file in the folder exactly once, or imports one that is missing.

The checker does not judge drawing quality. The set was rendered as a contact sheet at 72 px, 20 px and 16 px in the dark and light themes and reviewed by eye.

## Using the set

`src/icons/index.ts` exports:

- `icons`: a record from icon name to the SVG markup, read at build time with Vite's `?raw` suffix. Each value is a string.
- `IconName`: the union of the names, derived from `icons`.
- `iconNames`: the names as an array, in alphabetical order.

```ts
import { icons, type IconName } from './icons';

const name: IconName = 'terminal';
const markup = icons[name];
```

The markup comes from files in this repository, so it is trusted. The checker keeps it free of script and link content. A shared component that wraps these strings is not part of this step.

## Adding an icon

1. Copy an existing file, such as `terminal.svg`, and keep its root element as it is.
2. Draw the shapes inside the 24 grid. Use only path, circle, rect, line, polyline, polygon and ellipse. Keep fill at `none`. Keep the drawing inside 2 to 22.
3. Save the file as `apps/ui/src/icons/<name>.svg`, with the name in lowercase and hyphens.
4. Add an import line and an entry to `apps/ui/src/icons/index.ts`. Keep both in alphabetical order.
5. Run `pnpm check:icons` in `apps/ui`, then `pnpm build`.
6. Add a row to the icon list in this file, with its source and where it is used.

A new icon that needs a fill, as `status-dot` does, is a change to the rules. Update `FILL_EXEMPT` in `scripts/check-icons.mjs` and the Checks section of this file in the same change. Only `status-dot` is exempt today.

## Open items

- The mockup still draws the sprite it had, including `i-shield` on the Known hosts item and the filled dots. Update it in its own change, then remove the deviations that no longer apply.
- The app does not yet import the set.
- The status dot needs a mapping from connection state to its color, which belongs to the component that renders it.
