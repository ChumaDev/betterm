// Locale negotiation, bundle loading, and the React provider and hook (ADR 0010, UI section).
// en-US is always loaded and is the fallback for each message. The ru bundle loads only when it is selected.
import { FluentBundle, FluentResource } from '@fluent/bundle';
import { negotiateLanguages } from '@fluent/langneg';
import {
  createContext,
  createElement,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useState,
  type ReactNode,
} from 'react';
import enUSSource from '../locales/en-US/app.ftl?raw';
import type { MessageArgs, MessageId } from './messages.gen';
import { readLanguagePreference, SYSTEM_LANGUAGE, writeLanguagePreference } from './preference';

/** The source of truth for every message, and the fallback for a message missing elsewhere. */
export const SOURCE_LOCALE = 'en-US';

/** Locales a user can run the app in. The en-XA pseudolocale is a test aid and is never selected. */
export const AVAILABLE_LOCALES: readonly string[] = [SOURCE_LOCALE, 'ru'];

type FormatArgs = Record<string, string | number>;

export type TranslateFn = <K extends MessageId>(id: K, ...args: MessageArgs<K>) => string;

export interface Localizer {
  /** The locales in use, in preference order. en-US is always among them. */
  readonly locales: readonly string[];
  readonly t: TranslateFn;
}

export type SourceLoader = (locale: string) => Promise<string>;

/** Each non-source locale is a lazy import, so it is a separate chunk that loads only when selected. */
const lazySources: Record<string, () => Promise<string>> = {
  ru: () => import('../locales/ru/app.ftl?raw').then((module) => module.default),
};

const loadLazySource: SourceLoader = (locale) => {
  const load = lazySources[locale];
  return load ? load() : Promise.reject(new Error(`no source is bundled for ${locale}`));
};

/**
 * Picks the locales to use from the requested languages, in preference order. The result always includes en-US,
 * so a message missing from the chosen locale still resolves.
 */
export function negotiateLocales(
  requested: readonly string[],
  available: readonly string[] = AVAILABLE_LOCALES,
): string[] {
  const matched = negotiateLanguages(requested, available, {
    strategy: 'filtering',
    defaultLocale: SOURCE_LOCALE,
  });
  return matched.includes(SOURCE_LOCALE) ? matched : [...matched, SOURCE_LOCALE];
}

/**
 * Builds a bundle from one .ftl source. Bidi isolation marks are off because no right-to-left locale ships yet.
 */
export function buildBundle(locale: string, source: string): FluentBundle {
  const bundle = new FluentBundle(locale, { useIsolating: false });
  bundle.addResource(new FluentResource(source));
  return bundle;
}

const sourceBundle = buildBundle(SOURCE_LOCALE, enUSSource);

function createLocalizer(locales: readonly string[], bundles: readonly FluentBundle[]): Localizer {
  const translate = ((id: string, args?: FormatArgs): string => {
    const dot = id.indexOf('.');
    const name = dot === -1 ? id : id.slice(0, dot);
    const attribute = dot === -1 ? undefined : id.slice(dot + 1);
    for (const bundle of bundles) {
      const message = bundle.getMessage(name);
      const pattern = attribute === undefined ? message?.value : message?.attributes[attribute];
      if (pattern) return bundle.formatPattern(pattern, args ?? null);
    }
    return id;
  }) as unknown as TranslateFn;
  return { locales, t: translate };
}

const SOURCE_LOCALIZER = createLocalizer([SOURCE_LOCALE], [sourceBundle]);

/**
 * Negotiates the locales for the requested languages and loads the bundles. A locale whose source fails to load is
 * skipped, and the result falls back to en-US. It never rejects.
 */
export async function loadLocalizer(
  languages: readonly string[],
  loadSource: SourceLoader = loadLazySource,
): Promise<Localizer> {
  const locales: string[] = [];
  const bundles: FluentBundle[] = [];
  for (const locale of negotiateLocales(languages)) {
    if (locale === SOURCE_LOCALE) {
      locales.push(locale);
      bundles.push(sourceBundle);
      continue;
    }
    try {
      const source = await loadSource(locale);
      locales.push(locale);
      bundles.push(buildBundle(locale, source));
    } catch {
      // The locale is unavailable, so the next one in the list, or en-US, serves its messages.
    }
  }
  return createLocalizer(locales, bundles);
}

export interface I18n {
  /** The primary locale, which also sets the document language. */
  readonly locale: string;
  readonly t: TranslateFn;
  /** `system` or a locale id: the choice made in Settings. */
  readonly languagePreference: string;
  /** Saves a new choice and switches the language at once. */
  readonly setLanguagePreference: (value: string) => void;
}

const I18nContext = createContext<I18n | null>(null);

export interface I18nProviderProps {
  children?: ReactNode;
  /**
   * Requested languages in preference order. Left out, the app uses the language chosen in Settings, or the browser's list
   * when that is `system`. A test passes a fixed list here.
   */
  languages?: readonly string[];
}

function browserLanguages(): readonly string[] {
  return typeof navigator === 'undefined' ? [] : navigator.languages;
}

/** Renders en-US at once, then switches to the negotiated locale when its bundle has loaded. */
export function I18nProvider({ children, languages }: I18nProviderProps) {
  const [localizer, setLocalizer] = useState<Localizer>(SOURCE_LOCALIZER);
  const [preference, setPreference] = useState(() => readLanguagePreference(AVAILABLE_LOCALES));
  const requested = useMemo(
    () => languages ?? (preference === SYSTEM_LANGUAGE ? browserLanguages() : [preference]),
    [languages, preference],
  );

  useEffect(() => {
    let active = true;
    loadLocalizer(requested)
      .then((next) => {
        if (active) setLocalizer(next);
      })
      .catch(() => {
        // Keep the localizer already on screen.
      });
    return () => {
      active = false;
    };
  }, [requested]);

  const setLanguagePreference = useCallback((value: string) => {
    writeLanguagePreference(value);
    setPreference(value);
  }, []);

  const locale = localizer.locales[0] ?? SOURCE_LOCALE;

  useEffect(() => {
    document.documentElement.lang = locale;
  }, [locale]);

  const value = useMemo<I18n>(
    () => ({ locale, t: localizer.t, languagePreference: preference, setLanguagePreference }),
    [locale, localizer, preference, setLanguagePreference],
  );
  return createElement(I18nContext.Provider, { value }, children);
}

/** Returns the locale and the translate function. It must be called inside I18nProvider. */
export function useI18n(): I18n {
  const value = useContext(I18nContext);
  if (value === null) throw new Error('useI18n must be called inside <I18nProvider>.');
  return value;
}
