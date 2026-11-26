# Localization

This folder documents how Betterm localizes its text. It applies ADR 0010, which decides the message format, the tools and the locale rules. ADR 0010 is authoritative. This file explains how to work with it.

## Summary

- **en-US is the source of truth.** Write each new string in en-US first.
- **Project Fluent (`.ftl`) is the only message format** for user-visible text in the Rust core, the server and the UI. Logs, debug output and developer-facing errors are not translated.
- **ru is the first translation.** A message missing from `ru` falls back to en-US for that message only.
- **en-XA is a pseudolocale.** It is generated from en-US to find hardcoded text. It is a test locale and is not a translation.
- **Translation runs on Weblate**, which is planned. The glossary in `docs/i18n/glossary.md` is the reference for translators.

## Where the files are

| Path | Contents | Status |
|---|---|---|
| `crates/betterm-core/i18n/en-US/betterm_core.ftl` | Source messages for the Rust core. | Present. The lookup that uses it is Planned (M1). |
| `crates/betterm-core/i18n/ru/betterm_core.ftl` | Russian messages for the Rust core. Same IDs and variables as en-US. | Present. |
| `crates/betterm-core/i18n.toml` | Loader settings: en-US as fallback, the `i18n` folder, and the domain `betterm_core`. | Present. |
| `crates/betterm-core/src/i18n.rs` | The message lookup, the `fl!` calls and the parity tests. | Present. See the status table below. |
| `apps/ui/src/locales/` | UI messages, one set per locale. | Planned (M1). The directory does not exist yet. |
| `docs/i18n/glossary.md` | English to Russian terms, register rules and plural forms. | Present. |
| `docs/i18n/README.md` | This file. | Present. |
| `README.ru.md` | The Russian README. It is the only translated document (ADR 0010, Open details 7). | Present. |
| `.github/workflows/ci.yml` | Jobs `ui` and `i18n-rust` run the checks in the section on parity checks. | Present. |

The server's messages use the same format when they are added. Planned (M2).

## Message format

Message IDs are lowercase and hyphen-separated, with the area or screen as the prefix. The core uses `vault-`, `ssh-host-key-` and `sync-`. The UI will use the screen or component, for example `hosts-empty-title` (ADR 0010, Open details 1). Fluent identifiers cannot contain dots, so IDs use hyphens only.

Variables are camelCase in Fluent, for example `$hostCount` (ADR 0010, Open details 1). The current files use single-word variables such as `$host`, `$count` and `$seconds`.

Counts use Fluent's `NUMBER()`, so each locale formats the digits (ADR 0010, Open details 4). A plural selects its form by CLDR category:

```ftl
sync-records-pending = { $count ->
    [one] { NUMBER($count) } change is waiting to sync.
   *[other] { NUMBER($count) } changes are waiting to sync.
}
```

Use `#` for file-level comments and `##` for section headers. A message ID is part of the contract with the translators. Renaming an ID breaks its translations, so treat a rename as a change that needs a review (ADR 0010, Consequences).

## Adding a message

1. Write the message in `en-US/betterm_core.ftl` with a new ID. Follow the ID rules above.
2. Add the same ID to `ru/betterm_core.ftl`, with the same variables. Translate it using the glossary.
3. Use the message lookup in code. Do not place visible text in code.
4. Run the checks described in the section on parity checks.

## Adding a locale

1. Choose a BCP 47 tag, such as `de`. Create `crates/betterm-core/i18n/<tag>/betterm_core.ftl` with every ID from en-US. Translate each message and keep its variables.
2. Use the plural categories of that language, as defined by CLDR. Check every plural message with the boundary counts in the next section.
3. Update the Rust tests before the new locale is merged. Two points are known gaps:
   - `embedded_files_load` asserts that exactly two languages are embedded. It must be updated.
   - The parity tests compare only `ru` with en-US. They must be extended to loop over every locale. Planned (M1).
4. Add the locale to the UI locale list, and to the Settings choice, once the UI exists. Planned (M1).
5. Add a glossary section for the language. The current glossary is English to Russian only. The register rules in it are a model for other languages.
6. Check that the UI font contains the glyphs for the script. ADR 0010 requires the font to be bundled with the app.
7. Add the locale to Weblate once Weblate is set up. Planned (M1).

Locale negotiation does not change. The app uses the system locale first, then the user's choice in Settings, and en-US last (ADR 0010, Locale selection).

## Plural forms

ADR 0010 names the categories as `one`, `few`, `many` and `other`. Russian uses all four. English uses `one` and `other`.

| Language | Category | Integers that take it |
|---|---|---|
| Russian | one | 1, 21, 31, 101, and any integer ending in 1 except 11 |
| Russian | few | 2–4, 22–24, and any integer ending in 2–4 except 12–14 |
| Russian | many | 0, 5–20, 25–30, and any integer ending in 0 or 5–9, or in 11–14 |
| Russian | other | Fractional numbers |
| English | one | 1 |
| English | other | Every other number, including 0 |

For Rust plural tests, ADR 0010 sets the boundary counts 1, 2, 5, 11, 21, 22 and 25. These counts cover the edges of the Russian categories.

## Pseudolocale rule (en-XA)

en-XA is generated from en-US at build time. Each message is transformed with accented letters, brackets around it and expanded length (ADR 0010, Locales and plurals). A UI test renders each screen in en-XA. Any visible text that is not transformed came from a hardcoded string, and the test fails.

Rules for developers:

1. Do not put visible text in code. Every user-visible string goes through the message lookup.
2. Do not translate en-XA by hand. It is generated.
3. Do not offer en-XA as a locale to users. It is a test locale.
4. Make layouts tolerate growth. Russian text is often longer than English, and en-XA expansion tests this.

Status: Planned (M1).

## Translation platform: Weblate

Weblate will read and write the `.ftl` files in this repository (ADR 0010, Translation process). It must be set up before the first translator is invited (ADR 0010, Open details 6). Status: Planned (M1).

Until Weblate is set up, the `.ftl` files in this repository are the only copy of the translations.

## Parity checks in CI

| Check | Job | What it checks | Status |
|---|---|---|---|
| Rust message tests | `i18n-rust` in `ci.yml` (`cargo test -p betterm-core --locked`) | Every en-US ID exists in `ru`, and the reverse. Variables match. Russian plural forms for the test counts. | The tests exist in `crates/betterm-core/src/i18n.rs` and pass locally (17 tests). ADR 0010 lists them as Planned (M1). |
| Rust tests, whole workspace | `test` in `ci.yml` (`cargo test --workspace --locked`) | The same tests, on Linux, macOS and Windows. | Present. |
| Generated UI message module | `ui` in `ci.yml` (`pnpm --dir apps/ui gen:messages --check`) | The committed generated module matches what the generator makes from en-US. | Planned (M1). |
| UI locale parity | `ui` in `ci.yml` (`pnpm --dir apps/ui check:locales`) | Each UI locale has the same IDs and variables as en-US. | Planned (M1). |
| UI tests and build | `ui` in `ci.yml` (`test` and `build`) | UI tests, including the en-XA screen test, and the build. | Planned (M1). |

The `ui` job is added with this document, and it fails until `apps/ui` exists, because the install step has no `package.json` or `pnpm-lock.yaml` to read.

## Missing translations and coverage

A key missing from `ru` falls back to en-US at runtime, for that message only (ADR 0010, Missing translations). A release requires complete `ru` coverage. Coverage is a CI report. Status: Planned (M1).

## Errors

Errors carry stable codes. A code is an identifier, not text, and it is not translated. The UI maps each code to a message ID. For example, the sync error `QuotaExceeded` is a code, and its text is in the `.ftl` files as `sync-quota-exceeded` (ADR 0010, Errors).

## Locale selection and settings

By default the app uses the system locale, negotiated against the available locales. If nothing matches, it uses en-US. The user can override the locale in Settings. The override is stored on the device, outside the vault, and it is not synced in v0.1 (ADR 0010, Locale selection and Open details 8). The Settings control is a text stub labelled Planned (M1) until the UI exists.

## Status

| Control | Status |
|---|---|
| en-US is the source, and ru is the first translation | Decided (ADR 0010, M1) |
| Fluent is the only message format | Decided (ADR 0010, M1) |
| Rust message lookup (`i18n.rs`) and the `fl!` compile-time check | Planned (M1), per ADR 0010. The code exists; see the parity checks section. |
| UI message lookup and generated module | Planned (M1) |
| en-XA pseudolocale and screen test | Planned (M1) |
| Plural tests in Rust | Planned (M1), per ADR 0010. Tests exist in `i18n.rs`. |
| ru coverage report | Planned (M1) |
| Locale override in Settings | Planned (M1). Text stub. |
| Weblate | Planned (M1). Set up before the first translator is invited. |
| Server messages | Planned (M2) |

## Known gaps

1. **ADR 0010 status line is behind the code.** It lists the Rust lookup and the plural tests as Planned (M1). `crates/betterm-core/src/i18n.rs` contains both, and the tests pass. The ADR status line should be reconciled with the code.
2. **Parity tests are fixed to `ru`.** They must cover every locale before a second locale is added.
3. **One `ru` message uses the lock term for a block.** `ssh-host-key-changed` says «заблокировал это подключение». The glossary gives block the word «прервал». The next pass over the file should change it.
4. **The UI does not exist yet.** The `ui` CI job fails until `apps/ui` and `apps/ui/pnpm-lock.yaml` are committed.
