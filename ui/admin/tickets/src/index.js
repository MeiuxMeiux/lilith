// li-tickets entry: registers the kit and the tickets triage element (li-tickets =
// catalog panel_tag(plugin "tickets", panel "tickets")).
import '../../../kit/src/index.js';
import '../components/Tickets.svelte';

export * as tickets from './api.js';
export { why } from './words.js';
