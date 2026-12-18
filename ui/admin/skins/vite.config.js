import { defineConfig } from 'vite';
import { svelte } from '@sveltejs/vite-plugin-svelte';

// Same build as ui/kit: one ES bundle registering li-skin-builder plus the kit it previews.
// dedupe keeps kit components (../../kit) on this package's single svelte runtime.
export default defineConfig({
  plugins: [
    svelte({
      compilerOptions: { customElement: true },
      // li-button wraps a native <button> (role and keys come free); the static-element
      // click lint cannot see through the custom element, so it is muted for li-* only.
      onwarn: (w, next) => (/^a11y_(click_events_have_key_events|no_static_element_interactions)$/.test(w.code) && /<li-/.test(w.message) ? null : next(w)),
    }),
  ],
  resolve: { dedupe: ['svelte'], ...(process.env.VITEST ? { conditions: ['browser'] } : {}) },
  // The kit sources and fonts.toml live in the sibling ui/kit package.
  server: { fs: { allow: ['.', '../../kit'] } },
  build: {
    lib: { entry: 'src/index.js', formats: ['es'], fileName: () => 'li-skin-builder.js' },
    target: 'es2022',
    minify: true,
    rolldownOptions: { output: { minify: true, comments: false } },
    cssCodeSplit: false,
    assetsInlineLimit: 0,
  },
  test: {
    environment: 'happy-dom',
    include: ['test/**/*.test.js'],
    setupFiles: ['test/setup.js'],
  },
});
