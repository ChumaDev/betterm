import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { App } from '../src/App';
import { I18nProvider } from '../src/i18n/loader';

describe('App', () => {
  it('renders the DESIGN strings in en-US', () => {
    const html = renderToStaticMarkup(
      createElement(I18nProvider, { languages: ['en-US'] }, createElement(App)),
    );
    expect(html).toContain('Locked vault');
    expect(html).toContain('>Unlock<');
    expect(html).toContain('Host key changed for router.');
    expect(html).toContain('The server presented a different key than the one saved on Oct 3, 2026.');
    expect(html).toContain('2 changes waiting to sync');
    expect(html).toContain('Creates a new recovery code and re-encrypts the vault.');
    expect(html).toContain('Master password');
  });
});
