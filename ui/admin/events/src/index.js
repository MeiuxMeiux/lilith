// li-events entry: registers the kit, the date/time controls (not in the kit bundle yet),
// the shared media picker and the events element (li-events = catalog panel_tag(plugin
// "events", panel "events")).
import '../../../kit/src/index.js';
import '../../../kit/components/Date.svelte';
import '../../../kit/components/Time.svelte';
import '../../media/src/picker.js';
import '../components/Events.svelte';

export * as events from './api.js';
export { why } from './words.js';
