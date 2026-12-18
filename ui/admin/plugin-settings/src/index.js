// li-admin-plugin-settings entry: registers the kit and the settings panel's custom
// elements (li-admin-plugin-settings, li-plugin-setting). The form comes from the
// plugin's JSON schema at runtime, so a new or changed schema needs no UI code.
import '../../../kit/src/index.js';
import '../components/Settings.svelte';

export { SECRET, defaults, fields, secretPaths } from './schema.js';
export { coerce, validate, validateAll } from './validate.js';
export { clean, dropped, exportSettings, importSettings, setAt } from './transfer.js';
export { LIST, endpoint, load, plugins, save } from './api.js';
