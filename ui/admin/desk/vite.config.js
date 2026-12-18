import { defineConfig } from 'vite';
import { svelte } from '@sveltejs/vite-plugin-svelte';

// Same build as ui/kit: one ES bundle registering li-admin-desk (the editorial desk).
// dedupe keeps kit components (../../kit) on this package's single svelte runtime.
export default defineConfig({
  plugins: [
    svelte({
      compilerOptions: { customElement: true },
      // li-button wraps a native <button> (role and keys come free); the static-element
      // click lint cannot see through the custom element, so it is muted for li-* only.
      // Child components (Stories, Story, Editor, Checklist, Links, ...) are plain Svelte inside li-admin-desk.
      onwarn: (w, next) => {
        if (w.code === 'options_missing_custom_element') return;
        if (/^a11y_(click_events_have_key_events|no_static_element_interactions)$/.test(w.code) && /<li-/.test(w.message)) return;
        next(w);
      },
    }),
  ],
  resolve: { dedupe: ['svelte'], ...(process.env.VITEST ? { conditions: ['browser'] } : {}) },
  // Kit sources live in ui/kit; tests drive the shell's real admin client.
  server: { fs: { allow: ['.', '../../kit', '../shell'] } },
  build: {
    lib: { entry: 'src/index.js', formats: ['es'], fileName: () => 'li-admin-desk.js' },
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
