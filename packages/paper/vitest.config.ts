import react from '@vitejs/plugin-react';
import { defineConfig } from 'vitest/config';

export default defineConfig({
  plugins: [react()],
  // Vitest empties CSS files by default, and the tests read the tokens.
  test: { environment: 'jsdom', css: true },
});
