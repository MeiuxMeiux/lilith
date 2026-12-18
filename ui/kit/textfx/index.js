// li-textfx engine: seeded, deterministic text animation as pure draw-op frames.
import './effects.js';

export { frame, define, names, chain, plain, MAX_GLYPHS } from './registry.js';
export { rand, seedOf, hashStr } from './prng.js';
export { layout, paint } from './draw.js';
