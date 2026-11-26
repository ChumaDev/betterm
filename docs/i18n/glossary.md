# Glossary: English to Russian

This glossary fixes the Russian term for each product word in Betterm's user-visible text. Translators use it for the `ru` messages in `crates/betterm-core/i18n/ru/` and for `README.ru.md`. It applies ADR 0010 (Translation process). The English term is the source. Where a note names a platform term, use that platform's own term in text about that platform.

Scope: UI text, and the messages of the Rust core and the server. Logs, debug output, error codes and developer-facing names (Vault Key, Wrap Key, step-up token, fork) stay in English (ADR 0010, One message format). The developer-facing terms below are listed so that documents read consistently, and they are not used in UI text.

Gender is given in the Note where it affects agreement.

## Register rules

1. **Address.** The UI addresses the user with the formal «вы». Write «вы», «ваш» and «вас» in lowercase inside a sentence. Never use «ты».
2. **Instructions and messages.** Use the imperative of the «вы» form: «Проверьте мастер-пароль.», «Попробуйте снова.»
3. **Buttons.** Use the verb in the infinitive: «Сохранить», «Разблокировать», «Отмена». The English rule is an imperative verb on a button. In Russian the infinitive is the standard command form on a button. The imperative «Сохраните» reads as a sentence, so it is not used on buttons. This is a deliberate choice, and a native reviewer should confirm it before the first release.
4. **Labels and headings.** Use noun phrases in sentence case: «Новое подключение». Capitalize the first word and proper names only.
5. **Errors.** Say what happened and what the user can do next. Do not blame the user. The `ru` messages in `betterm_core.ftl` follow this rule.
6. **The letter «ё».** Write «ё» where the word has it: «ещё», «всё», «её».
7. **Punctuation.** Use «ёлочки» for quotation marks in running text, and a spaced em dash «—».
8. **Numbers and units.** Format counts with Fluent `NUMBER()`. Put a non-breaking space (U+00A0) between a number and its unit, for example «64 МиБ».
9. **Plurals.** Select the form by CLDR category. See the plural table below.
10. **Latin names.** Keep product names and acronyms in Latin letters, and do not decline them. See the last section of this glossary.

### Plural forms

Russian uses four CLDR categories. The `ru` file names them as `[one]`, `[few]`, `[many]` and `*[other]`.

| Category | Integers that take it | Example with «изменение» |
|---|---|---|
| one | 1, 21, 31, 101, and any integer ending in 1 except 11 | 1 изменение ожидает синхронизации. |
| few | 2–4, 22–24, 32–34, and any integer ending in 2–4 except 12–14 | 2 изменения ожидают синхронизации. |
| many | 0, 5–20, 25–30, and any integer ending in 0 or 5–9, or in 11–14 | 5 изменений ожидают синхронизации. |
| other | Fractional numbers, such as 1,5 | (fractions only) |

English uses two categories. `one` is 1. `other` is every other number, including 0. The English `en-US` file therefore has a `one` and an `other` form only (ADR 0010, Locales and plurals).

## Status labels in documents

Use these forms in documents, in the same way that the English documents use the labels. The label names the milestone or the ADR.

| English | Russian | Note |
|---|---|---|
| Implemented | Реализовано | Built and working in the repository. Example: «Реализовано (M0)». |
| Planned | Запланировано | Not built yet. Always names the milestone: «Запланировано (M1)». |
| Decided | Решено | The design is decided, the code is not built. Names the ADR and milestone: «Решено (ADR 0007, M2)». |
| Accepted (ADR status) | Принят | Only for the status line of an ADR, such as «Статус: «Принят» (ADR 0004)». |
| pre-alpha | пре-альфа | The project's current release stage. |

Forbidden: «Готово», «Сделано» and «Работает» for Implemented, and «Планируется» and «В планах» for Planned.

## Accounts and access

| English | Russian | Note | Forbidden |
|---|---|---|---|
| account (server account) | аккаунт | A server account holds the encrypted sync data and signs in with OPAQUE (ADR 0005). The `ru` messages already use this term. Masculine. | учётка, учётная запись (in UI text), профиль, пользователь (for the account) |
| sign in | войти; button «Войти» | Starts a session with an account or a host. | логиниться, авторизоваться (in UI text) |
| sign out | выйти; button «Выйти» | Ends the login session. | разлогиниться |
| register, registration | зарегистрироваться; регистрация | Creates a server account. | создать учётную запись (in UI text) |
| master password | мастер-пароль | The password that protects the vault. The `ru` messages already use this term. Masculine. | главный пароль, пароль от хранилища |
| identity | учётные данные | A saved set of credentials for signing in to a host: a username, an optional password and an optional key reference (ARCHITECTURE, section 7.3). Written in the plural, so it takes plural agreement. | идентичность, личность, профиль, учётка |
| host | хост | A saved SSH target: an address, a port, and the identity to use (ARCHITECTURE, section 7.3). Masculine. "Сервер" is reserved for the sync server (сервер синхронизации) and for the operator of a machine («администратор сервера»). | сервер (for a saved host), машина, узел, устройство |
| hostname (the address field) | адрес хоста | The field can hold a DNS name or an IP address, so «адрес» covers both. | имя хоста (implies names only), домен |
| host key | ключ хоста | The public key that the SSH server presents. The user checks it before trusting the host. Masculine. | ключ сервера (confused with the keys of the sync server) |
| fingerprint | отпечаток | Shown as «отпечаток ключа». The algorithm name and the fingerprint value stay in Latin. Masculine. | хеш, слепок, контрольная сумма (a different concept) |
| known hosts | известные хосты | The host keys that the user has already accepted (ARCHITECTURE, section 5.2). This is the list name. | доверенные хосты (implies a trust policy), белый список, known_hosts (a file name only) |

## Vault and keys

| English | Russian | Note | Forbidden |
|---|---|---|---|
| vault | хранилище | The encrypted store of hosts, identities, keys, snippets and port forwards. The sync server keeps only its ciphertext. Neuter. The word also means the vault's storage on the server, as in «лимит хранилища». | сейф, волт, vault (in Latin in UI text) |
| item | элемент | One thing that the user stores in the vault: a host, an identity, a key, a snippet or a port forward. Masculine. | объект, запись (for an item) |
| record | запись | The encrypted unit that sync stores and checks (ADR 0007). The user sees items and changes, not records. Feminine. | элемент (for a record), документ |
| keychain | связка ключей | The operating system's store of passwords. macOS and GNOME use this term. On Windows, use the platform term «Диспетчер учётных данных» in text about Windows. Feminine. | брелок (obsolete), хранилище ключей (confused with the vault), кейчейн |
| unlock | разблокировать; noun разблокировка | To enter the master password so that the vault can be read. Button: «Разблокировать». | открыть (ambiguous with opening a host or a file), отпереть |
| lock | заблокировать; noun блокировка; state заблокировано | The vault cannot be read until it is unlocked. State text: «Хранилище заблокировано.» | закрыть (ambiguous with closing tabs or the app), запереть, заблокировать подключение (reserved for lock) |
| auto-lock | автоблокировка | Locks the vault after a period without use. | автолок |
| block (a connection) | прервать подключение | Betterm stops a connection, for example when a host key has changed. The host-key rules are a hard stop (ARCHITECTURE, section 9). This word keeps «заблокировать» for lock alone. | заблокировать подключение, отклонить подключение |
| recovery code | код восстановления | The string that the user writes down and keeps. It carries the recovery key and restores access to the vault (ADR 0006). Use this term in all UI text. Masculine. | резервный код (a term from two-factor login), код для восстановления |
| recovery key | ключ восстановления | The key that the recovery code carries (ARCHITECTURE, section 5.6). Use it when the text names the key itself. For the string the user keeps, use «код восстановления». Masculine. | рекавери-ключ, ключ востановления (misspelling) |
| rotation (of keys) | ротация ключей | The process that replaces the vault key and re-encrypts the vault (ADR 0006). Feminine. | смена ключей (reserved for password change), обновление ключей (confused with software updates), перевыпуск |
| password change | смена пароля | Changes the master or account password. A separate process from rotation (ADR 0006). Feminine. | обновление пароля |
| step-up (re-check before a sensitive action) | повторная проверка | The user proves identity again before an action such as a password change or a key rotation (ADR 0008). Say what is asked in the UI, for example «Подтвердите действие: введите пароль.» Feminine. The developer names step-up token and step-up login stay in English. | степ-ап, шаг вверх (a literal calque), усиленная аутентификация (suggests a different method) |

## Sync

| English | Russian | Note | Forbidden |
|---|---|---|---|
| sync (noun) | синхронизация | Verb: синхронизировать. Feminine. | синк |
| conflict (fork) | конфликт версий | Two devices changed the same item at the same time, so the vault holds more than one current version. The technical name is fork (ADR 0007). The user chooses which version to keep. Masculine. In developer text, fork stays in English. | форк (in UI text), дубль (a different meaning), ошибка (a conflict is not an error) |
| head | актуальная версия | A version of an item that no later version replaces (ADR 0007). A fork has more than one head. Feminine. | голова, верхушка, ветка |
| tombstone | метка удаления | The record that marks an item as deleted. It stays, so that the deletion reaches every device (ADR 0007). Feminine. | надгробие (a literal calque), удалённая запись (suggests that the record is gone), могила |
| pending | ожидает | A record, manifest or header that Betterm has received but cannot use yet (ADR 0007). Pending is not an error. Use «ожидает синхронизации», which the `ru` file already uses. | в очереди (suggests an order), отложено (suggests a user choice), висит |
| quota | лимит хранилища | The storage limit of an account on the sync server (ADR 0007). Masculine in «лимит». | квота, тариф, план |
| milestone | этап | Names the project stages M0 to M4 (docs/DESIGN.md). Keep the labels M0 to M4 in Latin letters. Masculine. | веха, спринт |

## SSH and sessions

| English | Russian | Note | Forbidden |
|---|---|---|---|
| session (SSH) | сеанс | One SSH connection with its terminal, shown as a tab (ARCHITECTURE, section 5.2). Masculine. | сессия (in UI text) |
| session (account login) | сеанс; for clarity «сеанс входа» | The signed-in state of an account on the sync server. Use «сеанс входа» where the sentence could mean either kind. Masculine. | сессия (in UI text) |
| port forwarding | перенаправление портов | The English qualifier becomes a Russian adjective: local is «локальное», remote is «удалённое», dynamic is «динамическое». Neuter. | проброс портов (colloquial), форвардинг, переадресация портов (a router term) |
| snippet | сниппет | A saved text or command that the user runs in a session. Plural: «сниппеты». Masculine. | фрагмент, скрипт (a script is a program), шаблон, заметка |

## Interface and project

| English | Russian | Note | Forbidden |
|---|---|---|---|
| Settings | Настройки | Where the interface language is set. | Параметры (use one term only) |
| locale | язык | In UI text, say «язык». The word locale stays in code. | локаль, регион (a different concept) |
| system locale | язык системы | The language that the operating system reports. This is the default. | системная локаль |
| locale override (Settings label) | Язык интерфейса | The Settings label. Its first option is «Системный», which means the system language. | — |
| crate | крейт | A Rust package. Masculine. Developer text only. | ящик, пакет (for a Rust crate), модуль (a different concept) |
| Cargo workspace | рабочее пространство Cargo | Developer text only. | рабочая область, воркспейс |

## Kept in Latin letters

These names and acronyms stay in Latin letters in Russian text. Do not decline them. When a Russian noun is attached to an acronym, join them with a hyphen, as in «SSH-ключ» and «SSH-сеанс».

- Acronyms: SSH, SFTP, Mosh, TLS, OPAQUE, Argon2id, HKDF, JSON, HTTP.
- Product and tool names: Betterm, Tauri, Rust, Cargo, Fluent, Weblate.
- Labels and identifiers that appear in the product: M0, M1, M2, M3, M4, ADR numbers, and file names.
- Fingerprint values, host names and command names.

Do not translate «Betterm» and do not decline it. Write «в Betterm», «Betterm не смог».

## Notes on the English source

These points are for translators and for the people who write the English text. They do not change the Russian terms above.

- **Recovery code and recovery key.** The English documents use both terms, sometimes for the same string. The user-facing term is recovery code (ADR 0006). The key that the code carries is the recovery key (ARCHITECTURE, section 5.6).
- **Lock and block.** English has two words, but Russian uses «заблокировать» for both. This glossary gives lock the word «заблокировать» and gives block (for a connection) the word «прервать». The `ru` message `ssh-host-key-changed` still says «заблокировал это подключение». The next pass over that file should change it to «прервал это подключение».
- **Server.** In English, "server" can mean the sync server or an SSH host. In Russian, use «хост» for the saved target and «сервер синхронизации» for the sync server.
