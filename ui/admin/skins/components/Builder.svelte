<svelte:options customElement={{ tag: 'li-skin-builder', shadow: 'open', extend: kit(css) }} />

<script>
  // li-skin-builder: the skin editor. Every edit from a panel is one {op} applied to an
  // immutable state and recorded, so undo/redo (buttons, Ctrl+Z / Ctrl+Shift+Z / Ctrl+Y
  // outside text fields) spans every edit, imports included. Export downloads the pack as
  // a deterministic stored zip (kernel pack layout); save/publish go only through the injected `store` (a SkinStore).
  // Below it, with the shell's `.api`, li-skin-diy sets the site default from seed colours.
  import { emit, kit } from '../../../kit/src/host.js';
  import { history } from '../src/history.js';
  import { apply, initial } from '../src/model.js';
  import { exportPack, importFiles, importPack } from '../src/pack.js';
  import { text } from '../src/tar.js';
  import css from './builder.css?inline';
  import './PalettePanel.svelte';
  import './TypePanel.svelte';
  import './ShapePanel.svelte';
  import './Preview.svelte';
  import './Diy.svelte';

  let { store = null, api = null } = $props();
  const me = $host();
  const h = history(initial());
  let s = $state.raw(h.state);
  let can = $state({ undo: false, redo: false });
  let variant = $state('dark');
  let status = $state({ text: '', bad: false });
  let rev = $state(0);
  let link;

  const sync = () => ((s = h.state), (can = { undo: h.canUndo, redo: h.canRedo }));
  const say = (t, bad = false) => (status = { text: t, bad });
  const onedit = (e) => (e.stopPropagation(), h.commit(apply(h.state, e.detail)) && sync());
  const undo = () => h.undo() && (sync(), say('Undone'));
  const redo = () => h.redo() && (sync(), say('Redone'));
  /** Programmatic API: replace the state through history (undoable). */
  me.load = (state) => h.commit(apply(h.state, { op: 'load', value: state })) && sync();
  me.edit = (e) => h.commit(apply(h.state, e)) && sync();
  Object.defineProperty(me, 'state', { get: () => h.state, configurable: true });

  function exportNow() {
    const bytes = exportPack(s);
    emit(me, 'export', { id: s.manifest.id, bytes });
    if (typeof URL.createObjectURL !== 'function') return say(`Exported ${s.manifest.id}.zip`);
    const url = URL.createObjectURL(new Blob([bytes], { type: 'application/zip' }));
    link.href = url;
    link.download = `${s.manifest.id}.zip`;
    link.click();
    URL.revokeObjectURL(url);
    say(`Exported ${s.manifest.id}.zip`);
  }

  async function importNow(e) {
    const files = e.detail.files;
    try {
      if (!files.length) throw new Error(e.detail.rejected[0]?.reason ?? 'no file');
      const read = async (f) => new Uint8Array(await f.arrayBuffer());
      const one = files.length === 1 && /\.(zip|tar)$/i.test(files[0].name);
      me.load(one
        ? importPack(await read(files[0]))
        : importFiles(Object.fromEntries(await Promise.all(files.map(async (f) => [f.name, text(await read(f))])))));
      say(`Imported ${h.state.manifest.id}`);
    } catch (err) {
      say(`Import failed: ${err.message}`, true);
    }
  }

  async function save() {
    if (!store) return say('No store connected', true);
    try {
      ({ rev } = await store.saveDraft(s.manifest.id, exportPack(s)));
      say(`Saved draft ${s.manifest.id} rev ${rev}`);
    } catch (err) {
      say(`Save failed: ${err.message}`, true);
    }
  }

  async function publish() {
    if (!store || !rev) return say('Save a draft first', true);
    try {
      await store.publish(s.manifest.id, rev);
      say(`Published ${s.manifest.id} rev ${rev}`);
    } catch (err) {
      say(`Publish failed: ${err.message}`, true);
    }
  }

  function onkeydown(e) {
    if (!(e.ctrlKey || e.metaKey) || e.composedPath().some((n) => n.localName === 'input')) return;
    const k = e.key.toLowerCase();
    if (k === 'z' && !e.shiftKey) (e.preventDefault(), undo());
    else if ((k === 'z' && e.shiftKey) || k === 'y') (e.preventDefault(), redo());
  }

  $effect(() => {
    me.addEventListener('keydown', onkeydown);
    return () => me.removeEventListener('keydown', onkeydown);
  });
</script>

<div class="bar" role="toolbar" aria-label="Skin builder">
  <li-button variant="secondary" disabled={!can.undo} onclick={undo}>Undo</li-button>
  <li-button variant="secondary" disabled={!can.redo} onclick={redo}>Redo</li-button>
  <li-button variant="secondary" onclick={exportNow}>Export pack</li-button>
  <li-file-drop accept=".zip,.tar,.toml,.css" multiple label="Import a pack (.zip, old .tar, or skin.toml + tokens.css)" onfiles={importNow}></li-file-drop>
  <li-button variant="secondary" onclick={save}>Save draft</li-button>
  <li-button onclick={publish} disabled={!rev}>Publish</li-button>
  <!-- svelte-ignore a11y_missing_attribute, a11y_consider_explicit_label -->
  <a bind:this={link} hidden aria-hidden="true"></a>
</div>
<p class="status" role="status" data-bad={status.bad || undefined}>{status.text}</p>
<div class="grid">
  <li-tabs label="Skin settings">
    <li-tab>Palette</li-tab><li-tab>Type</li-tab><li-tab>Shape</li-tab>
    <li-panel><li-skin-palette skin={s} {variant} {onedit}></li-skin-palette></li-panel>
    <li-panel><li-skin-type skin={s} {onedit}></li-skin-type></li-panel>
    <li-panel><li-skin-shape skin={s} {onedit}></li-skin-shape></li-panel>
  </li-tabs>
  <div>
    <li-radio-group label="Preview and edit variant" value={variant} onchange={(e) => (variant = e.detail.value)}>
      <li-radio value="dark" label="Dark"></li-radio>
      <li-radio value="light" label="Light"></li-radio>
    </li-radio-group>
    <li-skin-preview skin={s} {variant}></li-skin-preview>
  </div>
</div>
{#if api}<li-skin-diy {api}></li-skin-diy>{/if}
