// li-admin-plugins entry: registers the kit and the panel's custom elements
// (li-admin-plugins, li-plugin-card, li-admin-packs). Catalog data comes from the kernel
// at runtime, so a newly compiled plugin needs no UI code.
import '../../../kit/src/index.js';
import '../components/Plugins.svelte';

export { SENTENCES, describe, describeAll } from './caps.js';
export { REASONS, rejection, signerText } from './packs.js';
export { URLS, costText, deps, entry, money, packs, plugins, toggle, uninstall, upload } from './api.js';
