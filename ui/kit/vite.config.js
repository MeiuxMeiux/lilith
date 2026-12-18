import { defineConfig } from 'vite';
import { svelte } from '@sveltejs/vite-plugin-svelte';

// Library mode: one ES bundle that registers the li-* custom elements.
export default defineConfig({
  plugins: [svelte({ compilerOptions: { customElement: true } })],
  resolve: process.env.VITEST ? { conditions: ['browser'] } : {},
  build: {
    lib: { entry: 'src/index.js', formats: ['es'], fileName: () => 'li-kit.js' },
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
