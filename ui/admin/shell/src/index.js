// li-admin-shell entry: registers the kit (src/kit.js) and the shell's own elements. Every panel
// package (ui/admin/<pkg>: skins, fonts, account, ... tickets) is a lazy chunk imported the
// first time its tag mounts (src/panels.js); plugin panels register their own li-* tags there.
import './kit.js'; // kit minus the heavy LAZY elements (panels import those)
import '../components/Shell.svelte';

export { client, ApiError, MESSAGES, CSRF_HEADER } from './api.js';
export { panels } from './nav.js';
export { load, loadAll } from './panels.js';
