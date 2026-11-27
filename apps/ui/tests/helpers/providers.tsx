import type { ReactElement } from 'react';
import { ApiProvider } from '../../src/api/ApiContext';
import type { BettermApi } from '../../src/api/types';
import { I18nProvider } from '../../src/i18n/loader';

/** Wraps a component in the same providers the app has, with the backend chosen by the test. English only. */
export function withProviders(api: BettermApi, ui: ReactElement): ReactElement {
  return (
    <I18nProvider languages={['en-US']}>
      <ApiProvider value={api}>{ui}</ApiProvider>
    </I18nProvider>
  );
}
