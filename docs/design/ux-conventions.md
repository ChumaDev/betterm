# Betterm UX conventions

Status: draft 0.1, 2026-11-27. This note covers the desktop window (`docs/DESIGN.md` sections 3 to 5). Every control carries one status label, as `docs/ARCHITECTURE.md` requires: Implemented (Mx), Decided (ADR and milestone) or Planned (Mx). M1 is the v0.1 desktop release. Mod means Cmd on macOS and Ctrl on Linux and Windows.

## Purpose

This note records the layout, information and keyboard conventions that Betterm adopts. For each one it names the screen it belongs to and how far it is built. The conventions follow what users of SSH clients already expect, and they are restated here in our own words. No text, icon, logo, color, illustration or screenshot is taken from another product. The visual identity stays with `docs/brand` and `docs/design/tokens.json`.

Where a convention conflicts with `docs/DESIGN.md` or with the code, the conflict is listed under "Open conflicts". This note does not settle it.

## Status labels

- **Implemented (M1)**: in the repository and tested at M1. The label Implemented (M0) covers only the foundations.
- **Decided (ADR, milestone)**: the decision is recorded. The behaviour is not built.
- **Planned (milestone)**: not built. The milestone is named.

A control with no label is Planned for the milestone of its screen (the opening status line of `docs/DESIGN.md`).

## Conventions

### Hosts area (sidebar, DESIGN.md 5.1)

| Convention | Status |
|---|---|
| A labelled New host button will sit at the top of the hosts area, with a chevron that opens a menu. | Planned (M1). An icon button in the brand row opens the host dialog: Implemented (M1). |
| The menu will hold New host, Import hosts and New group. | Planned (M1). |
| Hosts are listed under their group names, and ungrouped hosts come last. A group is set by name in the host dialog. | Implemented (M1). |
| A search field above the list filters hosts as the user types. It matches name, address, user, group and tags. Esc clears it. | Implemented (M1). |
| Quick connect will connect to an address typed on the spot, as user@host:port, without saving a host. It will be reachable from the palette and from the hosts context menu. | Planned (M2). |
| Each host row will have a context menu with the host's actions. | Planned (M1). |

### Tab bar (DESIGN.md 5.9)

| Convention | Status |
|---|---|
| Each session has a tab with a status dot. A tab that is not connected shows a short state word. Each tab has a close control. | Implemented (M1). |
| A tab that gets output while it is not focused shows an activity dot. | Implemented (M1). |
| The plus control at the end of the bar opens a new tab through a host picker. | Planned (M1) for the picker. Today the plus control opens the command palette, and a host chosen there opens its tab: Implemented (M1). |
| Ctrl Tab and Ctrl Shift Tab move to the next and previous tab. | Implemented (M1). |

### Terminal header (DESIGN.md 4 and 5.9)

| Convention | Status |
|---|---|
| The header shows the host name and the address on the left. | Address: Implemented (M1). Host name in the header: Planned (M1). |
| On the right, icon buttons for search, the SFTP side panel and a more menu. | Search: Planned (M2). SFTP toggle: Planned (M2). More menu: Planned (M1). |

### Status bar (DESIGN.md 4)

| Convention | Status |
|---|---|
| The connection state, shown as a dot and a word, and the session time. | Implemented (M1). |
| Latency, when it is known. | Planned (M2). |
| The text encoding. | Planned (M1). |
| The terminal size, in columns and rows. | Planned (M1). |

### Command palette and window (DESIGN.md 3 and 5.11)

| Convention | Status |
|---|---|
| Ctrl K opens the palette even while the terminal has focus. | Implemented (M1). DESIGN.md question 2 stays open. |
| Hosts and actions are results. Up and Down move, Enter runs, Esc closes. The prefix `>` limits results to actions and `@` to hosts. | Implemented (M1). |
| A palette action will send Ctrl K to the terminal. | Planned (M1). |
| Shift Enter will run the selected item in a new tab. Enter already opens a host in a new tab, so Shift Enter has no separate effect yet. | Planned (M1). |
| The empty palette will list recent hosts and commands before the actions. | Planned (M4), with the rest of the palette polish. |
| Workspaces will save a set of sessions that open together. | Planned (M2). |
| A split view will show several sessions in one window. | Planned (M2). |
| Focus mode will hide the chrome around the terminal. | Planned (M2). |
| Command broadcast will send one input to several sessions. | Planned (M2). |
| The SFTP side panel will sit beside the terminal and collapse. | Planned (M2) for the panel and its toggle. |

## Shortcuts

The first rows are the conventions, with Mod written out for each platform. The other rows repeat `docs/DESIGN.md` section 6, so the table is complete. The status column gives the binding the code has today. Where a key differs from the code or from DESIGN.md, the row points to an item under "Open conflicts".

| Action | Linux and Windows | macOS | Status |
|---|---|---|---|
| Command palette | Ctrl K | Cmd K | Ctrl K: Implemented (M1). Cmd K: Planned (M1). |
| New host | Ctrl N | Cmd N | Ctrl N: Planned (M1). Ctrl Shift N: Implemented (M1). See conflict 1. |
| New tab | Ctrl T | Cmd T | Ctrl T: Planned (M1). Ctrl Shift T: Implemented (M1), opens the palette. See conflict 1. |
| Close current tab | Ctrl W | Cmd W | Ctrl W: Planned (M1). Ctrl Shift W: Implemented (M1). See conflict 1. |
| Next tab | Ctrl Tab | Ctrl Tab | Implemented (M1). |
| Previous tab | Ctrl Shift Tab | Ctrl Shift Tab | Implemented (M1). |
| Search terminal output | Ctrl F | Cmd F | Planned (M2). See conflict 1. |
| SFTP side panel toggle | Ctrl Shift M | Cmd Shift M | Planned (M2). See conflict 2. |
| Go to tab 1 to 9 | Ctrl 1 to 9 | Cmd 1 to 9 | Ctrl 1 to 9: Implemented (M1). Cmd 1 to 9: Planned (M1). |
| Reconnect tab | Ctrl Shift R | Cmd Shift R | Ctrl Shift R: Implemented (M1). Cmd Shift R: Planned (M1). |
| Sidebar show or hide | Ctrl Shift B | Cmd Shift B | Ctrl Shift B: Implemented (M1). Cmd Shift B: Planned (M1). |
| Settings | Ctrl , | Cmd , | Ctrl ,: Implemented (M1), opens the Settings placeholder. Cmd ,: Planned (M1). |
| Lock vault | Ctrl Shift L | Cmd Shift L | Planned (M1). |
| Quick connect | Ctrl Shift O | Cmd Shift O | Planned (M2). |
| Snippet runner | Ctrl Shift S | Cmd Shift S | Planned (M2). |
| Move focus between regions | F6, Shift F6 | F6, Shift F6 | Planned (M1). |
| Close palette or dialog | Esc | Esc | Implemented (M1). |
| Palette: move and run | Up, Down, Enter | Up, Down, Enter | Implemented (M1). |
| Palette: run in new tab | Shift Enter | Shift Enter | Planned (M1). |
| Copy and paste in the terminal | Ctrl Shift C, Ctrl Shift V | Cmd C, Cmd V | Planned (M1). |
| Terminal font size | Ctrl =, Ctrl -, Ctrl 0 | Cmd =, Cmd -, Cmd 0 | Planned (M1). |

- Ctrl C copies a selection and sends an interrupt when nothing is selected. Planned (M1).

## Open conflicts

1. **Shell keys on Linux and Windows.** Ctrl N, Ctrl T, Ctrl W and Ctrl F are line-editing keys that the shell uses. The code gives plain Ctrl letters to the shell, and a test enforces that (`apps/ui/tests/state.test.ts`). `docs/DESIGN.md` section 6 uses the Shift variants for the same actions. The convention names the plain keys, so the table shows them, but the Linux and Windows keys are not decided. On macOS, DESIGN.md section 6 gives New host as Cmd Shift N, while the convention gives Cmd N. Suggested: keep the Shift variants on Linux and Windows and use the convention keys on macOS. The maintainer decides.
2. **SFTP toggle key.** The convention gives Mod Shift M. `docs/DESIGN.md` section 6 gives Ctrl Shift E and Cmd Shift E. One of them must be chosen before M2 ships.
3. **SFTP milestone.** The convention places the panel in M2. `docs/DESIGN.md` section 2 places basic SFTP in v0.1 (M1) and dual-pane SFTP in M4. This note marks the panel Planned (M2). If basic SFTP stays in M1, the rows move to M1.
4. **Status line of DESIGN.md.** Its opening status line says no screen is implemented yet. This note labels the desktop shell Implemented (M1), because the shell is in the repository and tested. The convention list used the label "Implemented in v0.1". The project rules (rule 15 of the root rules file) require the milestone form, so this note writes Implemented (M1). The DESIGN.md status line needs an update when the maintainer agrees.
5. **Ctrl K.** `docs/DESIGN.md` question 2 is still open. The code already gives the palette the key, and this note follows the code.

## Not adopted

The following are not copied from other products. Each is written for Betterm.

- **Visual style.** The look comes from `docs/design/tokens.json` and `docs/brand`. No surface treatment, spacing scale, type treatment or component appearance is copied.
- **Colors.** The accent and the status colors come from `tokens.json`. No color is taken from another product.
- **Icons.** Every icon is drawn for Betterm on a 24 grid (`docs/DESIGN.md` section 10). No icon artwork is copied.
- **Logos and names.** No logo, wordmark or product name of another product is used. The app name is Betterm.
- **Copy.** Labels, errors and explanations are written for Betterm, in the languages set by ADR 0010. No sentence from another product's documentation or interface is reused.
- **Illustrations.** None. Empty states use one sentence and one action (`docs/DESIGN.md` section 7).
- **Onboarding and account flows.** No account-first sign-up, no plan or upgrade screen and no product tour. The first run creates a local vault (`docs/DESIGN.md` sections 5.1 and 5.2). Server accounts are a v0.2 feature under ADR 0005. They are not a convention taken from other products.
- **Local terminal and serial connections.** Outside the product scope. They are not added.
- **Telemetry prompts and generative features.** Not adopted (`docs/DESIGN.md` section 10).
