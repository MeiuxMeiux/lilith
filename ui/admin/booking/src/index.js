// li-booking entry: registers the kit, the date/time/calendar controls (not in the kit
// bundle yet) and the booking element (li-booking = catalog panel_tag(plugin "intake",
// panel "booking")).
import '../../../kit/src/index.js';
import '../../../kit/components/Date.svelte';
import '../../../kit/components/Time.svelte';
import '../../../kit/components/Calendar.svelte';
import '../components/Booking.svelte';

export * as booking from './api.js';
export { why } from './words.js';
