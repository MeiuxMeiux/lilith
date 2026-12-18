// UI review 2026-12-15 #2: the body texture (a gradient) must not tile in bands when the
// body is shorter than the viewport: the body fills the viewport, the texture paints
// once and stays put (no-repeat, fixed).
import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';

const css = readFileSync('tokens/base.css', 'utf8');
const body = css.match(/(?:^|\n)body\s*\{([^}]*)\}/)[1];

describe('base.css body texture', () => {
  it('fills the viewport and paints the texture once', () => {
    expect(body).toMatch(/background-image:\s*var\(--li-texture/);
    expect(body).toMatch(/min-height:\s*100dvh/);
    expect(body).toMatch(/background-repeat:\s*no-repeat/);
    expect(body).toMatch(/background-attachment:\s*fixed/);
  });
});
