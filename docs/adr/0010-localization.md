# ADR 0010: Localization with Project Fluent

Status: Accepted, 2026-11-26. Amended 2026-11-26: status labels for the controls, and the THREAT_MODEL reference for bundled assets

## Context

Betterm shows text in three places: the desktop and mobile UI, the Rust core (errors and status messages that reach the user), and the sync server (for example, the verification email on the hosted instance and the admin command output). Without a shared format, each place needs its own translation files and its own rules for plurals, and translators maintain the same sentence twice.

The launch locales are English (en-US) and Russian (ru). Russian has four plural categories (one, few, many, other) that a simple "singular or plural" switch cannot express. The format has to select by category name, so the Russian rules are visible in the source and not hidden in a numbered table.

This ADR decides the format, the tooling and the locale rules. It does not implement them. Implementation starts with the first user-visible strings.

## Decision

Status of the controls in this ADR: none is Implemented yet. The Rust and UI message lookup, the en-XA pseudolocale test, the generated-file drift check, the plural tests and the `ru` coverage report are Planned (M1). The server's messages are Planned (M2) (Open details 6).

### One message format

Project Fluent (`.ftl` files) is the only message format for every user-visible string in the Rust core, the server and the UI. Logs, debug output and developer-facing errors are not translated. They stay in English.

### Rust

- `fluent` 0.17 for the message format.
- `i18n-embed` 0.16 to embed the `.ftl` files in the binary and to negotiate the language.
- `i18n-embed-fl` 0.10.1 for the `fl!` macro. The macro checks each message key against the en-US file at compile time.
- A unit test checks the `ru` file: every key must exist in en-US, and the variables used in a message must match the variables in en-US.

### UI

- `@fluent/bundle` to resolve messages, and `@fluent/langneg` 0.7.0 to negotiate the language.
- Typed message IDs and their variables are generated from `en-US.ftl` by a script that uses `@fluent/syntax` 0.19.0. Using an ID that is not in en-US is a compile error.
- The generated module is committed. CI regenerates it and fails if the committed copy differs.

### Locales and plurals

- `en-US` is the source of truth. Developers write new strings there first.
- `ru` is the first translation.
- `en-XA` is a pseudolocale for detecting hardcoded strings. It is generated from en-US at build time, with accented letters, brackets and expanded length. A UI test renders each screen in en-XA. Any visible text that was not transformed came from a hardcoded string, and the test fails.
- Plural selection uses the CLDR categories `one`, `few`, `many` and `other` for Russian. en-US uses `one` and `other`.

### Locale selection

- By default, the app uses the system locale, negotiated against the available locales. If nothing matches, it uses en-US.
- The user can override the locale in Settings. The override is stored per device and is not synced.

### Translation process

- Translation is on Weblate. Weblate reads and writes the `.ftl` files in the repository.
- The glossary is `docs/i18n/glossary.md` (Planned, M1; the file does not exist yet). Translators use it for product terms such as "host", "vault" and "recovery key".
- Architecture documents and the threat model stay in English. `README.ru.md` is the only translated document.

### Missing translations

A key missing from `ru` falls back to en-US at runtime, for that message only. A release requires complete `ru` coverage. Coverage is a CI report.

### Errors

Errors carry stable codes. The code is an identifier, not text, and it is not translated. The UI maps each code to a message ID. For example, the sync error `QuotaExceeded` is a code, and its message text is in the `.ftl` files.

### Rejected alternatives

- **Lingui with PO catalogs.** Rejected. PO is a gettext format. Its plural forms are numbered slots (`msgstr[0]` to `msgstr[n]`) and do not name the CLDR categories. A translator or reviewer cannot see which form covers which count without reading the plural rule. Rust would need a gettext toolchain next to Fluent, so the core and the server would carry two formats.
- **Gettext in Rust.** Rejected for the same reason. It would add a second format to the Rust side.
- **Paraglide.** Rejected. Paraglide compiles messages to JavaScript functions. It has no Rust counterpart, and its message source format is not Fluent. It would cover the UI well, but the Rust core and the server would still need a second system.
- **react-i18next.** Rejected. Messages live in JSON resources with its own interpolation syntax. Plural forms are selected by key suffix (`_one`, `_few`, `_many`, `_other`). That works for Russian in the UI, but no Rust crate reads that format. The UI would carry a second message format beside the Fluent files that the core and the server use.

## Consequences

- A message ID is part of the contract between the code and the translators. Renaming an ID breaks its translations. The generated UI types turn a rename into a compile error, and the Rust `fl!` macro does the same (Planned, M1).
- Every user-visible string must go through the message lookup. The en-XA test enforces this in CI (Planned, M1).
- Russian text is often longer than English. Layouts (the mobile accessory row, the sidebar, dialogs and buttons) must tolerate growth. The en-XA expansion tests this (Planned, M1).
- The Rust plural test uses the counts 1, 2, 5, 11, 21, 22 and 25 for every plural message (Planned, M1). These counts cover the boundaries of the Russian `one`, `few` and `many` categories.
- Translations are loaded from the app package. The UI does not fetch translations or fonts at runtime (Planned, M1). This matches THREAT_MODEL 7.9, which allows only bundled assets to load, and I19, which forbids remote origins in the release CSP (Planned, M1).
- The UI font must include Cyrillic glyphs. The font is bundled with the app (Planned, M1).
- The server's user-facing text uses the same format (Planned, M2). Its error codes are stable and are not translated.

## Open details

1. **ID naming.** IDs are lowercase and hyphen-separated, with a prefix for the screen or component. Example: `hosts-empty-title`. Variables use camelCase in Fluent, for example `$hostCount`.
2. **Generated file and drift check.** The generator is `scripts/generate-ui-messages.mjs`. Its output is committed. CI regenerates it and fails on any difference.
3. **Binding.** No React binding package (`@fluent/react`) is used. A small hook over `@fluent/bundle` is written instead. This keeps one dependency out of the UI, and the hook is a few lines.
4. **Dates and numbers.** Counts inside messages use Fluent's `NUMBER()`. Standalone dates in the UI use the platform `Intl` APIs with the selected locale. The Rust core formats no user-visible dates in v0.1.
5. **Locale for the server email.** The server negotiates the language from the `Accept-Language` header of the registration request, against the available locales, with en-US as fallback. The language does not change the HTTP response, so it does not affect the enumeration rules in ADR 0008.
6. **Milestones.** The Rust and UI messages start with the first user-visible strings in M1. The server's messages start in M2. Weblate and the glossary are set up before the first translator is invited.
7. **Russian README.** `README.ru.md` is written when the Russian text is ready. It is the only translated document.
8. **Settings storage.** The locale override is stored in the local device settings, outside the vault. It is not synced in v0.1.
