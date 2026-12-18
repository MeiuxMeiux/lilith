// li-runs-board + li-runs-policy entry (DD-35): registers the kit controls they use and both
// elements. Mounted from the runs panel (one import line in index.js, deferred to DD-05W).
import '../../../kit/src/index.js';
import '../components/Board.svelte';
import '../components/Policy.svelte';

export * from './board_api.js';
