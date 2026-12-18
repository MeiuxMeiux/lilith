// li-admin-runs entry: registers the kit controls it uses and the runs panel (trips calendar,
// templates, move + bulk edit with preview and notify-all) and, under each trip's Bookings,
// li-runs-board (kids, paid, checks).
import '../../../kit/src/index.js';
import '../../../kit/components/Date.svelte';
import '../../../kit/components/Time.svelte';
import '../components/Runs.svelte';

export { BASE, bulk, cents, checkTemplate, dates, load, loadTemplates, move, patch, runs, saveTemplate, templates, why } from './api.js';
