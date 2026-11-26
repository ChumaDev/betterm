import { describe, expect, it, vi } from 'vitest';
import { loadLocalizer, negotiateLocales } from '../src/i18n/loader';

describe('negotiateLocales', () => {
  it('selects ru for a Russian browser and keeps en-US as the fallback', () => {
    expect(negotiateLocales(['ru-RU', 'en-US'])).toEqual(['ru', 'en-US']);
  });

  it('maps a regional English locale onto en-US', () => {
    expect(negotiateLocales(['en-GB'])).toEqual(['en-US']);
  });

  it('falls back to en-US when no requested language is available', () => {
    expect(negotiateLocales(['de-DE', 'fr'])).toEqual(['en-US']);
  });

  it('falls back to en-US for an empty list', () => {
    expect(negotiateLocales([])).toEqual(['en-US']);
  });

  it('never selects the en-XA pseudolocale', () => {
    expect(negotiateLocales(['en-XA'])).toEqual(['en-US']);
  });

  it('honours the order of the requested languages', () => {
    expect(negotiateLocales(['fr', 'ru', 'en-US'])).toEqual(['ru', 'en-US']);
  });
});

describe('loadLocalizer', () => {
  it('translates into ru when ru is negotiated', async () => {
    const i18n = await loadLocalizer(['ru-RU']);
    expect(i18n.locales).toEqual(['ru', 'en-US']);
    expect(i18n.t('lock-title')).toBe('Хранилище заблокировано');
  });

  it('never loads the ru source for an English user', async () => {
    const loadSource = vi.fn(async () => '');
    const i18n = await loadLocalizer(['en-US'], loadSource);
    expect(loadSource).not.toHaveBeenCalled();
    expect(i18n.locales).toEqual(['en-US']);
    expect(i18n.t('lock-title')).toBe('Locked vault');
  });

  it('falls back to en-US for each message that the ru source lacks', async () => {
    const i18n = await loadLocalizer(['ru'], async () => 'host-key-changed-close = Закрыть\n');
    expect(i18n.t('host-key-changed-close')).toBe('Закрыть');
    expect(i18n.t('lock-title')).toBe('Locked vault');
  });

  it('falls back to en-US when the ru source cannot be loaded', async () => {
    const i18n = await loadLocalizer(['ru'], async () => {
      throw new Error('offline');
    });
    expect(i18n.locales).toEqual(['en-US']);
    expect(i18n.t('lock-title')).toBe('Locked vault');
  });

  it('formats a placeholder into the ru pattern', async () => {
    const i18n = await loadLocalizer(['ru']);
    expect(i18n.t('host-key-changed-title', { host: 'router' })).toBe('Ключ хоста для router изменился.');
  });
});

describe('plural selection in the UI bundles', () => {
  // The counts match the boundaries of the Russian one, few and many categories (ADR 0010, Consequences).
  const ruExpected: Array<[number, string]> = [
    [1, '1 изменение ожидает синхронизации'],
    [2, '2 изменения ожидают синхронизации'],
    [5, '5 изменений ожидают синхронизации'],
    [11, '11 изменений ожидают синхронизации'],
    [21, '21 изменение ожидает синхронизации'],
    [22, '22 изменения ожидают синхронизации'],
    [25, '25 изменений ожидают синхронизации'],
  ];

  it.each(ruExpected)('ru count %i', async (count, expected) => {
    const i18n = await loadLocalizer(['ru']);
    expect(i18n.t('sync-pending-count', { count })).toBe(expected);
  });

  it.each([
    [1, '1 change waiting to sync'],
    [2, '2 changes waiting to sync'],
  ])('en-US count %i', async (count, expected) => {
    const i18n = await loadLocalizer(['en-US']);
    expect(i18n.t('sync-pending-count', { count })).toBe(expected);
  });
});
