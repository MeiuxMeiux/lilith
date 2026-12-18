<svelte:options customElement={{ tag: 'li-admin-plugin-settings', shadow: 'open', props: { plugin: { type: 'String', reflect: true } }, extend: kit(css) }} />

<script>
  // li-admin-plugin-settings: one plugin's settings form, built at runtime from the JSON
  // schema its manifest names (no per-plugin UI code). The shell hands it `.api`; without
  // a `plugin` it lists the plugins that have settings. Edits validate inline; Save sends
  // only declared, non-secret values. Export downloads `{plugin, settings}` JSON with every
  // secret dropped; Import merges a file and reports the secret/unknown keys it ignored.
  import { emit, kit } from '../../../kit/src/host.js';
  import { load, plugins, save } from '../src/api.js';
  import { defaults, fields } from '../src/schema.js';
  import { exportSettings, importSettings, setAt } from '../src/transfer.js';
  import { validateAll } from '../src/validate.js';
  import css from './settings.css?inline';
  import './Field.svelte';

  let { api = null, plugin = '' } = $props();
  const me = $host();
  let chosen = $state('');
  let list = $state([]);
  let fs = $state([]);
  let values = $state({});
  let errors = $state({});
  let status = $state({ text: '', bad: false });
  const id = $derived(plugin || chosen);
  const count = $derived(Object.keys(errors).length);
  const say = (text, bad = false) => (status = { text, bad });

  $effect(() => {
    if (plugin || !api) return;
    plugins(api).then((l) => (list = l), (e) => say(e.message, true));
  });

  $effect(() => {
    fs = [];
    if (!id || !api) return;
    load(api, id).then(
      ({ schema, values: v }) => {
        fs = fields(schema);
        values = { ...defaults(fs), ...v };
        errors = {};
        say('');
      },
      (e) => say(e.message, true),
    );
  });

  function onsetting(e) {
    const { path, value, error } = e.detail;
    values = setAt(values, path, value);
    const next = { ...errors };
    if (error) next[path] = error;
    else delete next[path];
    errors = next;
  }

  async function submit(e) {
    e?.preventDefault();
    errors = validateAll(fs, values);
    if (count) return say(`Fix ${count === 1 ? 'the setting' : `${count} settings`} marked below, then save again.`, true);
    try {
      await save(api, id, fs, values);
      say('Settings saved.');
      emit(me, 'settings-saved', { plugin: id });
    } catch (err) {
      say(err.message, true);
    }
  }

  function exportFile() {
    const text = exportSettings(id, fs, values);
    emit(me, 'settings-export', { plugin: id, text });
    try {
      const a = document.createElement('a');
      a.href = URL.createObjectURL(new Blob([text], { type: 'application/json' }));
      a.download = `${id}-settings.json`;
      a.click();
      URL.revokeObjectURL(a.href);
    } catch {
      /* no download support (tests, locked-down shells): the event above carries the file */
    }
    say('Settings exported. Secrets are never included.');
  }

  async function onfiles(e) {
    const file = e.detail?.files?.[0];
    if (!file) return say('That file was not accepted (JSON up to 256 KB).', true);
    try {
      const r = importSettings(id, fs, values, await file.text());
      values = r.values;
      errors = validateAll(fs, values);
      const skip = r.ignored.length ? ` Ignored ${r.ignored.length} key(s) the form does not take: ${r.ignored.join(', ')}.` : '';
      say(`Imported ${file.name}. Review and save.${skip}`, Object.keys(errors).length > 0);
    } catch (err) {
      say(err.message, true);
    }
  }
</script>

<section class="stack" aria-labelledby="h">
  <h2 id="h">Plugin settings{#if id}: {id}{/if}</h2>
  {#if !plugin}
    {#if list.length}
      <li-select label="Plugin" value={chosen} onchange={(e) => (chosen = e.detail.value)}>
        {#each list as p (p.id)}<li-option value={p.id}>{p.label}</li-option>{/each}
      </li-select>
    {:else}
      <p class="note" role="status">No installed plugin has settings yet.</p>
    {/if}
  {/if}
  {#if fs.length}
    <form class="stack" novalidate aria-labelledby="h" onsubmit={submit}>
      {#each fs as f (f.path)}
        <li-plugin-setting field={f} value={values[f.key]} {errors} {onsetting}></li-plugin-setting>
      {/each}
      <div class="row">
        <li-button data-act="save" onclick={submit}>Save settings</li-button>
        <li-button data-act="export" variant="secondary" onclick={exportFile}>Export JSON</li-button>
      </div>
    </form>
    <li-file-drop accept=".json,application/json" max-size="262144" label="Import settings: drop a JSON export or press Enter to browse" onfiles={onfiles}></li-file-drop>
  {:else if id && !status.bad}
    <p class="note" role="status">Loading settings.</p>
  {/if}
  <p class={status.bad ? 'err' : 'note'} role="status" aria-live="polite">{status.text}</p>
</section>
