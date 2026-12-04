# Betterm UX conventions

Status: draft 0.1, 2026-11-27. This note covers the desktop window (`docs/DESIGN.md` sections 3 to 5). Every control carries one status label, as `docs/ARCHITECTURE.md` requires: Implemented (Mx), Decided (ADR and milestone) or Planned (Mx). M1 is the v0.1 desktop release. Mod means Cmd on macOS and Ctrl on Linux and Windows.

## Purpose

This note records the layout, information and keyboard conventions that Betterm adopts. For each one it names the screen it belongs to and how far it is built. The conventions follow what users of SSH clients already expect, and they are restated here in our own words. No text, icon, logo, color, illustration or screenshot is taken from another product. The visual identity stays with `docs/brand` and `docs/design/tokens.json`.

Where a convention conflicts with `docs/DESIGN.md` or with the code, the conflict is listed under "Open conflicts". This note does not settle it.

## Status labels

- **Implemented (SSH slice)**: in the repository and tested at M1. The label Implemented (M0) covers only the foundations.
- **Decided (ADR, milestone)**: the decision is recorded. The behaviour is not built.
- **Planned (milestone)**: not built. The milestone is named.

A control with no label is Planned for the milestone of its screen (the opening status line of `docs/DESIGN.md`).

## Conventions

### Hosts area (sidebar, DESIGN.md 5.1)

| Convention | Status |
|---|---|
| A labelled New host button will sit at the top of the hosts area, with a chevron that opens a menu. | Planned (M1). An icon button in the brand row opens the host dialog: Implemented (SSH slice). |
| The menu will hold New host, Import hosts and New group. | Planned (M1). |
| Hosts are listed under their group names, and ungrouped hosts come last. A group is set by name in the host dialog. | Implemented (SSH slice). |
| A search field above the list filters hosts as the user types. It matches name, address, user, group and tags. Esc clears it. | Implemented (SSH slice). |
| Quick connect will connect to an address typed on the spot, as user@host:port, without saving a host. It is reachable from the palette, the host row menu and the tab menu. | Implemented (M1, local vault). |
| Each host row will have a context menu with the host's actions. | Planned (M1). |

### Tab bar (DESIGN.md 5.9)

| Convention | Status |
|---|---|
| Each session has a tab with a status dot. A tab that is not connected shows a short state word. Each tab has a close control. | Implemented (SSH slice). |
| A tab that gets output while it is not focused shows an activity dot. | Implemented (SSH slice). |
| The plus control at the end of the bar opens a new tab through a host picker. | Planned (M1) for the picker. Today the plus control opens the command palette, and a host chosen there opens its tab: Implemented (SSH slice). |
| Ctrl Tab and Ctrl Shift Tab move to the next and previous tab. | Implemented (SSH slice). |

### Terminal header (DESIGN.md 4 and 5.9)

| Convention | Status |
|---|---|
| The header shows the host name and the address on the left. | Address: Implemented (SSH slice). Host name in the header: Planned (M1). |
| On the right, icon buttons for search, the SFTP side panel and a more menu. | Search: Planned (M2). SFTP toggle: Implemented (SSH slice) as a placeholder. More menu: Planned (M1). |

### Status bar (DESIGN.md 4)

| Convention | Status |
|---|---|
| The connection state, shown as a dot and a word, and the session time. | Implemented (SSH slice). |
| Latency, when it is known. | Planned (M2). |
| The text encoding. | Planned (M1). |
| The terminal size, in columns and rows. | Planned (M1). |

### Command palette and window (DESIGN.md 3 and 5.11)

| Convention | Status |
|---|---|
| Ctrl K opens the palette even while the terminal has focus. | Implemented (SSH slice). DESIGN.md question 2 stays open. |
| Hosts and actions are results. Up and Down move, Enter runs, Esc closes. The prefix `>` limits results to actions and `@` to hosts. | Implemented (SSH slice). |
| A palette action will send Ctrl K to the terminal. | Planned (M1). |
| Shift Enter will run the selected item in a new tab. Enter already opens a host in a new tab, so Shift Enter has no separate effect yet. | Planned (M1). |
| The empty palette will list recent hosts and commands before the actions. | Planned (M4), with the rest of the palette polish. |
| Workspaces will save a set of sessions that open together. | Planned (M2). |
| A split view will show several sessions in one window. | Planned (M2). |
| Focus mode will hide the chrome around the terminal. | Planned (M2). |
| Command broadcast will send one input to several sessions. | Planned (M2). |
| The SFTP side panel will sit beside the terminal and collapse. | Planned (M1) for the panel. The toggle is Implemented (SSH slice) as a placeholder. |

## Shortcuts

The first rows are the conventions, with Mod written out for each platform. The other rows repeat `docs/DESIGN.md` section 6, so the table is complete. The status column gives the binding the code has today. Where a key differs from the code or from DESIGN.md, the row points to an item under "Open conflicts".

| Action | Linux and Windows | macOS | Status |
|---|---|---|---|
| Command palette | Ctrl K | Cmd K | Implemented (SSH slice). |
| New host | Ctrl Shift N | Cmd N | Implemented (SSH slice). |
| New tab | Ctrl Shift T | Cmd T | Implemented (SSH slice). The plus control opens the palette until the host picker lands (Planned M1). |
| Close current tab | Ctrl Shift W | Cmd W | Implemented (SSH slice). |
| Next tab | Ctrl Tab | Ctrl Tab | Implemented (SSH slice). |
| Previous tab | Ctrl Shift Tab | Ctrl Shift Tab | Implemented (SSH slice). |
| Search terminal output | Ctrl Shift F | Cmd F | Planned (M2). |
| SFTP side panel toggle | Ctrl Shift M | Cmd Shift M | Implemented (SSH slice) as a placeholder. The panel contents are Planned (M1). |
| Go to tab 1 to 9 | Ctrl 1 to 9 | Cmd 1 to 9 | Ctrl 1 to 9: Implemented (SSH slice). Cmd 1 to 9: Planned (M1). |
| Reconnect tab | Ctrl Shift R | Cmd Shift R | Ctrl Shift R: Implemented (SSH slice). Cmd Shift R: Planned (M1). |
| Sidebar show or hide | Ctrl Shift B | Cmd Shift B | Ctrl Shift B: Implemented (SSH slice). Cmd Shift B: Planned (M1). |
| Settings | Ctrl , | Cmd , | Ctrl ,: Implemented (SSH slice), opens the Settings placeholder. Cmd ,: Planned (M1). |
| Lock vault | Ctrl Shift L | Cmd Shift L | Planned (M1). |
| Quick connect | Ctrl Shift O | Cmd Shift O | Planned (M4, with the palette polish). |
| Snippet runner | Ctrl Shift S | Cmd Shift S | Planned (M2). |
| Move focus between regions | F6, Shift F6 | F6, Shift F6 | Planned (M1). |
| Close palette or dialog | Esc | Esc | Implemented (SSH slice). |
| Palette: move and run | Up, Down, Enter | Up, Down, Enter | Implemented (SSH slice). |
| Palette: run in new tab | Shift Enter | Shift Enter | Planned (M1). |
| Copy and paste in the terminal | Ctrl Shift C, Ctrl Shift V | Cmd C, Cmd V | Planned (M1). |
| Terminal font size | Ctrl =, Ctrl -, Ctrl 0 | Cmd =, Cmd -, Cmd 0 | Planned (M1). |

- Ctrl C copies a selection and sends an interrupt when nothing is selected. Planned (M1).

## Decided keys and milestones

1. Linux and Windows use Ctrl Shift for application shortcuts that the shell would otherwise use (N, T, W, F). Plain Ctrl letters belong to the shell. The test in apps/ui/tests/state.test.ts enforces this. macOS uses Cmd. DESIGN.md section 6 is updated to match.
2. The SFTP side panel toggle is Mod Shift M, as the code binds it. DESIGN.md section 6 is updated to match.
3. Basic SFTP browsing is M1 (v0.1), as DESIGN.md section 2 states. Dual-pane SFTP is M4.

## Open conflicts

4. The opening status line of DESIGN.md still says no screen is implemented. This note labels the shell Implemented (SSH slice). The maintainer decides when DESIGN.md is updated.
5. DESIGN.md question 2 (Ctrl K against the shell) is still open. The code gives the palette the key, and so does this note.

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
