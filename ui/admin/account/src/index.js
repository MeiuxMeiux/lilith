// li-admin-account entry: registers the kit and the account panel's custom elements
// (li-admin-account, li-account-devices, -sessions, -roles, -invites, -recovery).
import '../../../kit/src/index.js';
import '../components/Account.svelte';

export { URLS, REASONS, account, assignable, linkFor, reason } from './account.js';
export { addPasskey, decodeCreation, encodeAttestation } from './register.js';
