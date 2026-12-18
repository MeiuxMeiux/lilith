// li-admin-readiness entry: registers the kit and the setup-readiness card (checklist with
// fix-it links, the guarded switches beside it).
import '../../../kit/src/index.js';
import '../components/Readiness.svelte';

export { BASE, REASON_MIN, check, load, red, setSwitch, state, sw, why } from './api.js';
