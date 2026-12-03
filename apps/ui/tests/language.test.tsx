// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { LanguageChooser } from '../src/components/LanguageChooser';
import { I18nProvider } from '../src/i18n/loader';
import { readLanguagePreference, writeLanguagePreference } from '../src/i18n/preference';

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  window.localStorage.clear();
});

const AVAILABLE = ['en-US', 'ru'];

describe('language preference storage', () => {
  it('reads a saved available locale, and treats anything else as system', () => {
    writeLanguagePreference('ru');
    expect(readLanguagePreference(AVAILABLE)).toBe('ru');
    writeLanguagePreference('fr');
    expect(readLanguagePreference(AVAILABLE)).toBe('system');
    writeLanguagePreference('en-XA');
    expect(readLanguagePreference(AVAILABLE)).toBe('system');
    window.localStorage.clear();
    expect(readLanguagePreference(AVAILABLE)).toBe('system');
  });

  it('falls back to system when storage refuses to read, and does not throw on write', () => {
    vi.spyOn(Storage.prototype, 'getItem').mockImplementation(() => {
      throw new Error('storage denied');
    });
    vi.spyOn(Storage.prototype, 'setItem').mockImplementation(() => {
      throw new Error('storage denied');
    });
    expect(readLanguagePreference(AVAILABLE)).toBe('system');
    expect(() => writeLanguagePreference('ru')).not.toThrow();
  });
});

describe('LanguageChooser', () => {
  it('switches the interface to the chosen language and keeps the choice', async () => {
    render(
      <I18nProvider>
        <LanguageChooser />
      </I18nProvider>,
    );
    const select = screen.getByRole('combobox', { name: 'Interface language' });
    fireEvent.change(select, { target: { value: 'ru' } });

    expect(await screen.findByRole('combobox', { name: 'Язык интерфейса' })).toBeTruthy();
    expect(window.localStorage.getItem('betterm.language')).toBe('ru');
  });
});
