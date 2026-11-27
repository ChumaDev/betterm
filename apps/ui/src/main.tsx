import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import { VaultGate } from './components/VaultGate';
import { ApiProvider } from './api/ApiContext';
import { api } from './api/client';
import { I18nProvider } from './i18n/loader';
// Only the subsets the app needs: Latin, Latin Extended and Cyrillic (ru locale).
// The default fontsource entry pulls in every unicode-range subset.
import '@fontsource/geist/latin-400.css';
import '@fontsource/geist/latin-500.css';
import '@fontsource/geist/latin-600.css';
import '@fontsource/geist/latin-ext-400.css';
import '@fontsource/geist/latin-ext-500.css';
import '@fontsource/geist/latin-ext-600.css';
import '@fontsource/geist/cyrillic-400.css';
import '@fontsource/geist/cyrillic-500.css';
import '@fontsource/geist/cyrillic-600.css';
import '@fontsource/geist-mono/latin-400.css';
import '@fontsource/geist-mono/latin-500.css';
import '@fontsource/geist-mono/latin-ext-400.css';
import '@fontsource/geist-mono/latin-ext-500.css';
import '@fontsource/geist-mono/cyrillic-400.css';
import '@fontsource/geist-mono/cyrillic-500.css';
import '@xterm/xterm/css/xterm.css';
import './styles/tokens.css';
import './styles/app.css';

const container = document.getElementById('root');
if (!container) throw new Error('index.html has no #root element.');

createRoot(container).render(
  <StrictMode>
    <I18nProvider>
      <ApiProvider value={api}>
        <VaultGate />
      </ApiProvider>
    </I18nProvider>
  </StrictMode>,
);
