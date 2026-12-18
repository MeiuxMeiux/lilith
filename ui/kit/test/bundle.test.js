import { existsSync } from 'node:fs';
import { describe, expect, it } from 'vitest';

// Runs only after `just ui-build`: the shipped bundle registers every element so far.
describe.runIf(existsSync('dist/li-kit.js'))('dist/li-kit.js', () => {
  it('defines every li-* element of this part', async () => {
    await import('../dist/li-kit.js');
    for (const tag of ['li-button', 'li-input', 'li-switch', 'li-check', 'li-radio', 'li-radio-group',
      'li-select', 'li-tabs', 'li-modal', 'li-toast', 'li-tooltip', 'li-slider',
      'li-table', 'li-tree', 'li-color-picker', 'li-file-drop', 'li-focal-point', 'li-upload', 'li-card-bg', 'li-share', 'li-command-palette', 'li-player', 'li-viz',
      'li-toggle', 'li-segmented', 'li-chip-picker', 'li-card-picker', 'li-modal-drill']) {
      expect(customElements.get(tag), tag).toBeTypeOf('function');
    }
  });
});
