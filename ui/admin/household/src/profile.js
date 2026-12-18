// li-admin-profile entry (DD-37): registers the kit controls it uses and the staff profile
// element. Mounted from the household panel (one import line in index.js, deferred to the
// wire card, like DD-35's board).
import '../../../kit/src/index.js';
import '../components/Profile.svelte';

export * from './profile_api.js';
