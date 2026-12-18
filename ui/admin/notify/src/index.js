// li-admin-notify entry: registers the kit, li-time (not in the kit bundle yet) and the
// my-notifications panel (per-kind switches, digest time).
import '../../../kit/src/index.js';
import '../../../kit/components/Time.svelte';
import '../components/Notify.svelte';

export { BASE, LABELS, load, prefs, row, setDigest, setKind, why } from './api.js';
