// li-admin-pages entry: registers the kit and the pages editor element (li-admin-pages).
import '../../../kit/src/index.js';
import '../../media/src/picker.js';
import '../../../kit/components/Date.svelte';
import '../../../kit/components/Time.svelte';
import '../components/Pages.svelte';

export * as pages from './api.js';
export * as post from './post.js';
export { block, problems, rows } from './blocks.js';
export { why } from './words.js';
