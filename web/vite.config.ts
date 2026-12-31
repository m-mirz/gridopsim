import { svelte } from '@sveltejs/vite-plugin-svelte';
import type { Plugin } from 'vite';
import { defineConfig } from 'vitest/config';

/**
 * The page needs nothing from anywhere else. Pages cannot set headers, so this is a meta tag. Build
 * only: the dev server needs its own connections.
 */
function contentSecurityPolicy(): Plugin {
  const policy = [
    "default-src 'self'",
    "script-src 'self' 'wasm-unsafe-eval'",
    "style-src 'self'",
    "img-src 'self' data:",
    "object-src 'none'",
    "base-uri 'self'",
  ].join('; ');
  return {
    name: 'gridopsim-csp',
    apply: 'build',
    transformIndexHtml: () => [
      { tag: 'meta', attrs: { 'http-equiv': 'Content-Security-Policy', content: policy }, injectTo: 'head-prepend' },
    ],
  };
}

export default defineConfig({
  // Where GitHub Pages serves it.
  base: '/gridopsim/',
  worker: { format: 'es' },
  plugins: [svelte(), contentSecurityPolicy()],
  test: { include: ['src/**/*.test.ts'] },
});
