# ADR 0004: License

Status: Accepted, 2026-11-26. Amended 2026-11-26: the source of the `LICENSE-AGPL` text (Decision, rule 2), the crate `betterm-secret`, and the status of the license files and fields (Open details).

## Context

Betterm is an open-source project. Until this decision, no license had been chosen. The repository had no `LICENSE` file and no `license` field in any `Cargo.toml`. An earlier draft at this path compared five options (split licenses, one permissive license, one copyleft license). This ADR records the choice and replaces that draft.

The license has to fit two distribution patterns:

- The sync server is run by operators, including the official hosted instance. It is network-facing. A modified copy can be run as a closed service, with no obligation to publish the changes, unless the license requires it.
- The clients are installed on user devices and distributed through platform stores and package managers. They hold the security-sensitive code: key handling, host key verification, and vault merge logic. Some of them will be distributed through the iOS App Store and Google Play.

The decision must be in place before the first public release (M1) and before outside contributions are accepted, because the contributor terms depend on it.

## Decision

The project uses a split license, by crate and app:

| Component | License | SPDX identifier |
|---|---|---|
| `crates/betterm-server` (library, binary, and Docker image build) | GNU Affero General Public License, version 3 or later | `AGPL-3.0-or-later` |
| `crates/betterm-secret`, `betterm-crypto`, `betterm-vault`, `betterm-ssh`, `betterm-sftp`, `betterm-sync`, `betterm-core` | Mozilla Public License, version 2.0 | `MPL-2.0` |
| All future apps (`apps/desktop`, `apps/ui`, and any mobile shell) | Mozilla Public License, version 2.0 | `MPL-2.0` |

`betterm-secret` is in the workspace (Implemented, M0; ADR 0009). It has an entry in the table so that every crate has one, as the license check requires.

Rules that follow:

1. Each crate's `Cargo.toml` has a `license` field with the SPDX identifier from the table. Implemented (M0) for all eight crates in the workspace, including `betterm-secret`.
2. The license texts are stored at the repository root as `LICENSE-AGPL` and `LICENSE-MPL`. Their sources are:
   - `LICENSE-MPL`: the official MPL 2.0 text, from `https://www.mozilla.org/media/MPL/2.0/index.txt`. Implemented (M0): the file is in the repository.
   - `LICENSE-AGPL`: a verbatim copy of the AGPL-3.0-or-later text from the SPDX license-list-data repository, `https://raw.githubusercontent.com/spdx/license-list-data/main/text/AGPL-3.0-or-later.txt`. The official source, `https://www.gnu.org/licenses/agpl-3.0.txt`, was unreachable from the build environment, so the SPDX copy is used for now. Implemented (M0): the file is in the repository.

   The `LICENSE-AGPL` text is checked against `https://www.gnu.org/licenses/agpl-3.0.txt` before the first release (Open details 1). License text is never typed from memory. If a copy cannot be made, the file is not created, and the check in Open details stays open.
3. Contributions are made under the Developer Certificate of Origin 1.1. Each commit carries a `Signed-off-by:` line. Betterm does not use a Contributor License Agreement. Decided (ADR 0004). DCO enforcement is Planned (Open details 4).
4. This decision adds no license header and no license claim to source files. Decided (ADR 0004).

### Reasoning

**AGPL-3.0-or-later for the server.** AGPL-3.0 section 13 requires that a modified version, when users interact with it remotely over a network, offers those users its Corresponding Source. This closes the gap that matters most here: a closed, hosted fork of the sync service. The server enforces rules that clients depend on, such as write rules, quotas, and sequence checks. Users of a hosted instance must be able to see whether the running code still enforces them. Operators who run an unmodified server have no obligation beyond the license notices.

**MPL-2.0 for the clients.** MPL-2.0 is file-level copyleft. A modified file that is distributed stays available under MPL-2.0. The larger work that contains it may carry other terms (MPL-2.0 section 3.3). So changes to key handling or host key verification must be published when they ship, and the app can still be distributed together with code under store-specific terms. MPL-2.0 also contains an express patent grant from contributors.

**App store distribution.** The Free Software Foundation considers the iOS App Store terms incompatible with the GPL. GPL-family apps are therefore not distributed there in practice. MPL-2.0 does not contain the terms that cause the conflict. It does not require installation information, and it does not restrict the distribution channel. This is why MPL-2.0 is compatible with App Store distribution, and why the clients do not use a GPL-family license.

### Rejected alternatives

- **AGPL-3.0 for everything.** Rejected. It is the strongest protection for the hosted service, but it conflicts with App Store distribution of the clients, and it makes library reuse of the workspace crates harder.
- **Permissive license (MIT or Apache-2.0) for the clients, AGPL for the server.** Rejected for the clients. A fork could ship changed key handling or host key verification without publishing the change. Those files are the code users are asked to trust. Apache-2.0 includes a patent grant and MIT does not, but neither keeps modified files open. MPL-2.0 gives both the file-level copyleft and the patent grant.
- **Permissive license for everything.** Rejected. A hosted provider could run a closed, modified server, which directly weakens the project's own hosted service.
- **MPL-2.0 for everything.** Rejected. MPL-2.0 does not require source to be offered when a modified server is only run as a network service. A hosted fork would have no obligation to publish its changes.
- **Contributor License Agreement.** Rejected. A CLA would allow relicensing later, for example to add a commercial license. It adds friction for contributors. This decision accepts the cost of the alternative: relicensing later needs the consent of every contributor, or a rewrite of their code.

## Consequences

- Dependency licenses must be compatible with the license under which each dependency is used. The allow-list in `deny.toml` includes `MPL-2.0` and `AGPL-3.0-or-later` for the workspace crates, and it rejects any license outside its list. Implemented (M0) in `deny.toml`. The cargo-deny job in CI is Planned until its first green run.
- The Docker image carries the license identifier and the source repository URL in its OCI image labels, and the README states where the corresponding source is. The unauthenticated health response carries only its status, so it cannot carry the source offer. An operator who modifies the server must offer the modified source to the users who interact with it, under AGPL-3.0 section 13. Planned (M2).
- A modified MPL-2.0 file that is distributed stays MPL-2.0. Existing copyright and license notices in such files must be kept. Decided (ADR 0004).
- Contributors keep their copyright. Each contribution is certified under the DCO. Relicensing later needs the consent of every contributor. Decided (ADR 0004).
- No commercial dual license is assumed. This decision does not add one.
- The repository has `LICENSE-MPL` and `LICENSE-AGPL`, and it has no plain `LICENSE` file. A public release waits for the check of `LICENSE-AGPL` against gnu.org (Open details 1).

## Open details

1. **License texts.** `LICENSE-MPL` and `LICENSE-AGPL` are in the repository (Implemented, M0). `LICENSE-AGPL` is copied from the SPDX source in Decision, rule 2. Before the first release, compare it with `https://www.gnu.org/licenses/agpl-3.0.txt`, and record the date and the result in this ADR (Planned, before the first release). If the gnu.org text cannot be fetched at that time, the release waits, and this check stays open.
2. **`Cargo.toml` license fields.** Implemented (M0) for the eight crates in the workspace: `betterm-server` has `AGPL-3.0-or-later`, and the other seven, including `betterm-secret`, have `MPL-2.0`. `scripts/check-dependency-rules.mjs` checks them.
3. **Source file headers.** Decided for v0.1: no per-file license header (CLAUDE.md rule 16). The question of adding the MPL-2.0 Exhibit A notice to new files is left for review before the first release.
4. **DCO enforcement.** Not set. Proposed: a pull request check that every commit has a `Signed-off-by:` line. Planned. Add it with the contributing guide, before outside contributions are accepted.
5. **Store terms review.** Recommended before the M3 Android release and the M4 iOS release: a short legal review of the Google Play and App Store terms against MPL-2.0. This is a recommendation. This decision does not depend on it.
6. **Trademark.** "Betterm" is a working codename. A trademark policy is separate from the license and is not part of this decision.
7. **Other documents.** `README.md` (the license section) and `docs/ARCHITECTURE.md` (section 13) state the same SPDX source and the same pending check against gnu.org as Decision, rule 2 and Open details 1.
