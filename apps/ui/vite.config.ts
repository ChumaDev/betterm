import react from '@vitejs/plugin-react';
import { defineConfig } from 'vitest/config';

export default defineConfig({
  plugins: [react()],
  test: {
    environment: 'node',
    include: ['tests/**/*.test.{ts,tsx}'],
    // The token tests read the stylesheets as text (?raw). Vitest returns an empty string for CSS unless the
    // file is in this list, so the list names the styles folder.
    css: { include: [/src\/styles\/[^?]+\.css/] },
  },
});
