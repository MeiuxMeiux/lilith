// li-admin-waivers entry: registers the kit and the waivers panel (versions, diff, publish
// with step-up, expiry, signed list with PDF links).
import '../../../kit/src/index.js';
import '../../../kit/components/Date.svelte';
import '../components/Waivers.svelte';

export { BASE, docs, draft, expiry, live, load, pdf, publish, signed, why } from './api.js';
export { diff } from './diff.js';
