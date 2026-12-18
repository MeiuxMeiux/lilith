// BETA-UI-02: scrollbars. Every visible scrollbar (html and each scroll container, open
// shadow roots included) has >= 4 px to scroll, and none is left on the browser default
// colors (computed scrollbar-color must not be `auto`; the skins set --li-scrollbar-*).
import { test, expect, findings, triage, note } from '../rig/sweep.js';

// Open findings (follow-up cards), the page x bar for a panel's spill; none open now.
const KNOWN = {};

test('scrollbars: no bar for < 4 px of overflow', async ({ sweep }) => {
  const { fail, open } = triage(findings(sweep.rows, 'bars'), KNOWN);
  note('bar', open);
  expect(fail, 'visible scrollbar with < 4 px overflow').toEqual([]);
  const seen = sweep.rows.reduce((n, r) => n + r.seen, 0);
  expect(seen, 'real scrollbars were measured (headless must not hide them)').toBeGreaterThan(0);
});

test('scrollbars: every scroll container wears themed colors', async ({ sweep }) => {
  const { fail, open } = triage(findings(sweep.rows, 'colors'), KNOWN);
  note('colors', open);
  expect(fail, 'scroll container on default scrollbar colors').toEqual([]);
});
