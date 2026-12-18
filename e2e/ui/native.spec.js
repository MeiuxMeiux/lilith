// BETA-UI-02: zero native select / checkbox / radio / file inputs anywhere in the DOM
// (open shadow roots included), on every route and skin: the kit's li-* controls replace them.
import { test, expect, findings, triage, note } from '../rig/sweep.js';

// No open findings. The kit picker's hidden, labelled file input inside the li-file-drop /
// li-upload shadow root is the one allowed native control (rig/measure.js, notes/ui.md).
const KNOWN = {};

test('native: no native select/checkbox/radio/file input', async ({ sweep }) => {
  const { fail, open } = triage(findings(sweep.rows, 'native'), KNOWN);
  note('native', open);
  expect(fail, 'native form controls in the DOM').toEqual([]);
  expect(sweep.rows.length, 'the sweep measured every route x skin x width').toBe(
    (sweep.panels.length * 3 - sweep.errors.filter((e) => e.includes('never mounted')).length) * 5 + 30,
  );
});
