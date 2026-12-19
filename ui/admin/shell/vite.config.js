import { defineConfig } from 'vite';
import { svelte } from '@sveltejs/vite-plugin-svelte';
import { output, sizes } from './vite.chunks.js';

// Kit-style lib build: the entry registers the kit and li-admin-shell; every panel package
// is a lazy hashed chunk under dist/chunks (layout and size copies: vite.chunks.js).
// dedupe keeps kit components (../../kit) on this package's single svelte runtime.
export default defineConfig({
  plugins: [
    svelte({
      compilerOptions: { customElement: true },
      // li-button wraps a native <button> (role and keys come free); the static-element
      // click lint cannot see through the custom element, so it is muted for li-* only.
      onwarn: (w, next) => (/^a11y_(click_events_have_key_events|no_static_element_interactions)$/.test(w.code) && /<li-/.test(w.message) ? null : next(w)),
    }),
    sizes(),
  ],
  resolve: { dedupe: ['svelte'], ...(process.env.VITEST ? { conditions: ['browser'] } : {}) },
  // Kit sources live in ui/kit; the skin builder panel in the sibling ui/admin/skins.
  server: { fs: { allow: ['.', '../../kit', '../skins', '../fonts', '../account', '../plugin-settings', '../keys', '../plugins', '../costs', '../mail', '../held', '../roles', '../site', '../community', '../desk', '../commerce', '../sms', '../seasons', '../pages', '../media', '../onboarding', '../curtain', '../coin', '../licences', '../clients', '../funnels', '../visits', '../waivers', '../household', '../runs', '../dayof', '../crew', '../readiness', '../notify', '../reports'] } },
  build: {
    lib: { entry: 'src/index.js', formats: ['es'], fileName: () => 'li-admin-shell.js' },
    target: 'es2022',
    minify: true,
    rolldownOptions: { output: { minify: true, comments: false, ...output } },
    cssCodeSplit: false,
    assetsInlineLimit: 0,
  },
  test: {
    environment: 'happy-dom',
    include: ['test/**/*.test.js'],
    setupFiles: ['test/setup.js'],
  },
});
