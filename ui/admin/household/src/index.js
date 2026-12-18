// li-admin-household entry: registers the kit and the staff household panel (households with
// flags, sealed medical detail behind a logged reason) with the staff profile it opens.
import '../../../kit/src/index.js';
import '../components/Profile.svelte';
import '../components/Household.svelte';

export { BASE, households, load, medical, REASON_MIN, why } from './api.js';
