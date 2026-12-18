// li-admin-mail entry: registers the kit and the mail admin's custom elements
// (li-admin-mail plus its panels: inbox, compose, broadcasts, deliverability).
import '../../../kit/src/index.js';
import '../components/Mail.svelte';

export * as mail from './api.js';
export { dollars, idem, sendError } from './money.js';
