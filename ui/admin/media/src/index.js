// li-admin-media entry: registers the kit, the library panel (li-admin-media) and the
// shared picker (li-media-picker).
import '../../../kit/src/index.js';
import '../components/Media.svelte';
import './picker.js';

export * as media from './api.js';
export { todo } from './library.js';
