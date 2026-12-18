// li-admin-visits entry: registers the kit, li-date (not in the kit bundle yet) and the
// visits panel (range, totals + sparkline, top pages, referrers, devices, forget).
import '../../../kit/src/index.js';
import '../../../kit/components/Date.svelte';
import '../components/Visits.svelte';

export { BASE, forget, load, needsStepUp, rows, summary, why } from './api.js';
