//! Message lookup for the core (ADR 0010).
//!
//! The messages are in `i18n/{locale}/betterm_core.ftl` and are embedded in the binary, so no
//! translation is fetched at runtime. The [`fl!`] macro checks each message ID and each variable
//! against the en-US file at compile time.

use core::time::Duration;
use std::sync::LazyLock;

use betterm_sync::SyncError;
use i18n_embed::fluent::{FluentLanguageLoader, NegotiationStrategy, fluent_language_loader};
use i18n_embed::{DesktopLanguageRequester, I18nEmbedError, LanguageLoader};
use i18n_embed_fl::fl;
use rust_embed::RustEmbed;
use unic_langid::LanguageIdentifier;

#[derive(RustEmbed)]
#[folder = "i18n/"]
struct Localizations;

/// Messages in the system locale, with en-US for anything missing. Built on first use.
static SYSTEM_LOADER: LazyLock<FluentLanguageLoader> = LazyLock::new(|| locale_loader(None));

/// Returns a loader for the locale that `explicit` names, then for the system locales, then en-US.
///
/// `explicit` is a BCP 47 tag such as `ru`. A tag that does not parse, or a locale with no message
/// file, is skipped, and the lookup moves on to the next choice.
#[must_use]
pub fn locale_loader(explicit: Option<&str>) -> FluentLanguageLoader {
    let mut requested: Vec<LanguageIdentifier> = explicit
        .and_then(|tag| tag.parse().ok())
        .into_iter()
        .collect();
    requested.extend(DesktopLanguageRequester::requested_languages());
    negotiate(&all_languages_loader(), &requested)
}

/// Narrows `loader` to the requested languages. The loader keeps en-US as the last resort.
fn negotiate(
    loader: &FluentLanguageLoader,
    requested: &[LanguageIdentifier],
) -> FluentLanguageLoader {
    loader.select_languages_negotiate(requested, NegotiationStrategy::Filtering)
}

/// A loader with every embedded language loaded. Until it is narrowed, en-US is the active language.
fn all_languages_loader() -> FluentLanguageLoader {
    let loader = fluent_language_loader!();
    // The files are embedded at build time, so a failure here is a build defect. The tests load
    // the same files and fail if they cannot.
    let _ = load_all(&loader);
    // Fluent 0.16 does not register its builtins by default, and NUMBER() is what ADR 0010 uses for
    // counts. Without this, every NUMBER() renders as an error. The loader's bundles are shared by
    // every narrowed loader, so this runs once.
    loader.with_bundles_mut(|bundle| {
        let _ = bundle.add_builtins();
    });
    loader
}

fn load_all(loader: &FluentLanguageLoader) -> Result<(), I18nEmbedError> {
    let languages = loader.available_languages(&Localizations)?;
    loader.load_languages(&Localizations, &languages)
}

/// Describes a sync error for the user, in the system locale.
///
/// The text names no record, item, host, or key (ADR 0007).
#[must_use]
pub fn describe_sync_error(error: &SyncError) -> String {
    describe_with(&SYSTEM_LOADER, error)
}

fn describe_with(loader: &FluentLanguageLoader, error: &SyncError) -> String {
    match error {
        SyncError::QuotaExceeded => fl!(loader, "sync-quota-exceeded"),
        SyncError::Integrity => fl!(loader, "sync-integrity-error"),
        SyncError::RateLimited { retry_after } => {
            let seconds = whole_seconds(*retry_after);
            fl!(loader, "sync-rate-limited", seconds = seconds)
        }
        // These variants have no message of their own yet. Listing them keeps a new variant from
        // reaching the user without a decision.
        SyncError::Unauthenticated
        | SyncError::TooLarge
        | SyncError::PreconditionFailed
        | SyncError::RollbackDetected
        | SyncError::Unavailable => fl!(loader, "sync-failed"),
    }
}

/// Rounds a retry delay up to whole seconds, with a minimum of one second.
fn whole_seconds(delay: Duration) -> u64 {
    let rounded = delay
        .as_secs()
        .saturating_add(u64::from(delay.subsec_nanos() > 0));
    rounded.max(1)
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};

    use fluent_syntax::ast::{
        CallArguments, Entry, Expression, InlineExpression, Message, Pattern, PatternElement,
    };
    use fluent_syntax::parser::parse;

    use super::*;

    const EN_US_SOURCE: &str = include_str!("../i18n/en-US/betterm_core.ftl");
    const RU_SOURCE: &str = include_str!("../i18n/ru/betterm_core.ftl");

    /// The message IDs the tests exercise. `every_message_id_is_listed_in_the_tests` keeps this in step with en-US.
    const ALL_IDS: &[&str] = &[
        "vault-locked",
        "vault-unlock-failed",
        "ssh-host-key-unknown",
        "ssh-host-key-changed",
        "sync-records-pending",
        "sync-quota-exceeded",
        "sync-rate-limited",
        "sync-integrity-error",
        "sync-failed",
    ];

    fn lang(tag: &str) -> LanguageIdentifier {
        tag.parse()
            .unwrap_or_else(|_| panic!("test language tag does not parse"))
    }

    /// Returns a loader narrowed to `tag` only, with no system languages mixed in.
    fn only(tag: &str) -> FluentLanguageLoader {
        negotiate(&all_languages_loader(), &[lang(tag)])
    }

    /// Removes the Unicode isolation marks that Fluent puts around placeables.
    fn strip(text: String) -> String {
        text.chars()
            .filter(|c| *c != '\u{2068}' && *c != '\u{2069}')
            .collect()
    }

    fn parse_source(source: &str) -> Vec<Message<&str>> {
        match parse(source) {
            Ok(resource) => resource
                .body
                .into_iter()
                .filter_map(|entry| match entry {
                    Entry::Message(message) => Some(message),
                    _ => None,
                })
                .collect(),
            Err((_, errors)) => panic!("message file does not parse: {errors:?}"),
        }
    }

    /// Message ID to the set of variables its pattern references, for one file.
    fn variables_by_id(source: &str) -> BTreeMap<String, BTreeSet<String>> {
        parse_source(source)
            .into_iter()
            .map(|message| {
                let mut names = BTreeSet::new();
                if let Some(value) = &message.value {
                    collect_pattern(value, &mut names);
                }
                (message.id.name.to_owned(), names)
            })
            .collect()
    }

    fn collect_pattern(pattern: &Pattern<&str>, out: &mut BTreeSet<String>) {
        for element in &pattern.elements {
            if let PatternElement::Placeable { expression } = element {
                collect_expression(expression, out);
            }
        }
    }

    fn collect_expression(expression: &Expression<&str>, out: &mut BTreeSet<String>) {
        match expression {
            Expression::Inline(inline) => collect_inline(inline, out),
            Expression::Select { selector, variants } => {
                collect_inline(selector, out);
                for variant in variants {
                    collect_pattern(&variant.value, out);
                }
            }
        }
    }

    fn collect_inline(inline: &InlineExpression<&str>, out: &mut BTreeSet<String>) {
        match inline {
            InlineExpression::VariableReference { id } => {
                out.insert(id.name.to_owned());
            }
            InlineExpression::FunctionReference { arguments, .. } => {
                collect_arguments(arguments, out);
            }
            InlineExpression::TermReference {
                arguments: Some(arguments),
                ..
            } => collect_arguments(arguments, out),
            InlineExpression::Placeable { expression } => collect_expression(expression, out),
            _ => {}
        }
    }

    fn collect_arguments(arguments: &CallArguments<&str>, out: &mut BTreeSet<String>) {
        for positional in &arguments.positional {
            collect_inline(positional, out);
        }
        for named in &arguments.named {
            collect_inline(&named.value, out);
        }
    }

    fn message_ids(source: &str) -> BTreeSet<String> {
        parse_source(source)
            .into_iter()
            .map(|message| message.id.name.to_owned())
            .collect()
    }

    #[test]
    fn embedded_files_load() {
        let loader = fluent_language_loader!();
        assert!(load_all(&loader).is_ok());
        assert_eq!(
            loader
                .available_languages(&Localizations)
                .map(|l| l.len())
                .ok(),
            Some(2)
        );
    }

    #[test]
    fn every_en_us_message_exists_in_ru() {
        let en = message_ids(EN_US_SOURCE);
        let ru = message_ids(RU_SOURCE);
        let missing: Vec<&String> = en.difference(&ru).collect();
        assert!(missing.is_empty(), "ru is missing: {missing:?}");
    }

    #[test]
    fn every_ru_message_exists_in_en_us() {
        let en = message_ids(EN_US_SOURCE);
        let ru = message_ids(RU_SOURCE);
        let extra: Vec<&String> = ru.difference(&en).collect();
        assert!(
            extra.is_empty(),
            "ru has IDs that en-US does not: {extra:?}"
        );
    }

    #[test]
    fn every_message_id_is_listed_in_the_tests() {
        let en = message_ids(EN_US_SOURCE);
        let listed: BTreeSet<String> = ALL_IDS.iter().map(|id| (*id).to_owned()).collect();
        assert_eq!(en, listed);
    }

    #[test]
    fn ru_variables_match_en_us() {
        let en = variables_by_id(EN_US_SOURCE);
        let ru = variables_by_id(RU_SOURCE);
        assert_eq!(en, ru);
    }

    #[test]
    fn russian_plurals_use_the_cldr_forms() {
        let ru = only("ru");
        let pending = |count: i32| strip(fl!(ru, "sync-records-pending", count = count));
        assert_eq!(pending(1), "1 изменение ожидает синхронизации.");
        assert_eq!(pending(2), "2 изменения ожидают синхронизации.");
        assert_eq!(pending(5), "5 изменений ожидают синхронизации.");
        assert_eq!(pending(21), "21 изменение ожидает синхронизации.");
    }

    #[test]
    fn russian_rate_limit_plurals_use_the_cldr_forms() {
        let ru = only("ru");
        let retry = |seconds: u64| strip(fl!(ru, "sync-rate-limited", seconds = seconds));
        assert!(retry(1).contains("через 1 секунду."));
        assert!(retry(3).contains("через 3 секунды."));
        assert!(retry(12).contains("через 12 секунд."));
        assert!(retry(22).contains("через 22 секунды."));
    }

    #[test]
    fn english_plurals_use_singular_and_other() {
        let en = only("en-US");
        let pending = |count: i32| strip(fl!(en, "sync-records-pending", count = count));
        assert_eq!(pending(1), "1 change is waiting to sync.");
        assert_eq!(pending(0), "0 changes are waiting to sync.");
    }

    #[test]
    fn every_message_resolves_in_both_locales() {
        for tag in ["en-US", "ru"] {
            let loader = only(tag);
            let texts = [
                strip(fl!(loader, "vault-locked")),
                strip(fl!(loader, "vault-unlock-failed")),
                strip(fl!(
                    loader,
                    "ssh-host-key-unknown",
                    host = "example.test",
                    fingerprint = "SHA256:example"
                )),
                strip(fl!(loader, "ssh-host-key-changed", host = "example.test")),
                strip(fl!(loader, "sync-records-pending", count = 3)),
                strip(fl!(loader, "sync-quota-exceeded")),
                strip(fl!(loader, "sync-rate-limited", seconds = 3_u64)),
                strip(fl!(loader, "sync-integrity-error")),
                strip(fl!(loader, "sync-failed")),
            ];
            for (id, text) in ALL_IDS.iter().zip(texts.iter()) {
                assert!(!text.is_empty(), "{tag} {id} is empty");
                assert!(!text.contains("{$"), "{tag} {id} has an unfilled placeable");
            }
        }
    }

    #[test]
    fn missing_locale_falls_back_to_en_us() {
        let en = strip(fl!(only("en-US"), "vault-locked"));
        let de = strip(fl!(only("de"), "vault-locked"));
        assert_eq!(de, en);
        assert!(en.starts_with("The vault is locked."));
    }

    #[test]
    fn regional_tag_selects_its_language() {
        let text = strip(fl!(only("ru-RU"), "vault-locked"));
        assert!(text.starts_with("Хранилище заблокировано."));
    }

    #[test]
    fn explicit_override_comes_before_the_system_locale() {
        let loader = locale_loader(Some("ru"));
        let text = strip(fl!(loader, "vault-locked"));
        assert!(text.starts_with("Хранилище заблокировано."));
    }

    #[test]
    fn unparsable_override_does_not_fail() {
        let loader = locale_loader(Some("not a tag!"));
        let text = strip(fl!(loader, "vault-locked"));
        assert!(!text.is_empty());
    }

    #[test]
    fn sync_errors_are_described_in_each_locale() {
        let errors = [
            SyncError::QuotaExceeded,
            SyncError::Integrity,
            SyncError::RateLimited {
                retry_after: Duration::from_secs(4),
            },
            SyncError::Unauthenticated,
            SyncError::TooLarge,
            SyncError::PreconditionFailed,
            SyncError::RollbackDetected,
            SyncError::Unavailable,
        ];
        for error in &errors {
            let en = describe_with(&only("en-US"), error);
            let ru = describe_with(&only("ru"), error);
            assert!(!en.is_empty());
            assert!(!ru.is_empty());
            assert_ne!(en, ru);
        }
    }

    #[test]
    fn rate_limit_text_carries_the_delay() {
        let error = SyncError::RateLimited {
            retry_after: Duration::from_secs(4),
        };
        assert!(strip(describe_with(&only("en-US"), &error)).contains("in 4 seconds."));
        assert!(strip(describe_with(&only("ru"), &error)).contains("через 4 секунды."));
    }

    #[test]
    fn retry_delay_rounds_up_with_a_minimum_of_one_second() {
        assert_eq!(whole_seconds(Duration::ZERO), 1);
        assert_eq!(whole_seconds(Duration::from_millis(400)), 1);
        assert_eq!(whole_seconds(Duration::from_millis(1_500)), 2);
        assert_eq!(whole_seconds(Duration::from_secs(30)), 30);
    }

    #[test]
    fn system_loader_produces_text() {
        assert!(!describe_sync_error(&SyncError::QuotaExceeded).is_empty());
    }
}
