// li-skin-builder entry: registers the kit (the preview renders real li-* components)
// and the builder's own custom elements. The SkinStore is injected: `el.store = memoryStore()`.
import '../../../kit/src/index.js';
import '../components/Builder.svelte';

export { memoryStore } from './store.js';
export { exportPack, importPack } from './pack.js';
