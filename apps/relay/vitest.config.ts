import { cloudflareTest } from '@cloudflare/vitest-plugin';
import { defineConfig } from 'vitest/config';

export default defineConfig({
  test: {
    include: ['test/**/*.test.ts'],
    testTimeout: 30_000,
  },
  plugins: [
    cloudflareTest({
      wrangler: { configPath: './wrangler.jsonc' },
      remoteBindings: false,
      miniflare: {
        // Small limits so the tests reach them with a few frames.
        bindings: { MAX_CLIENTS: '2', BYTES_PER_MINUTE: '200000' },
      },
    }),
  ],
});
