<script>
  // Check editor sheet: the admin-defined checklist every board shows (label, required for
  // "confirmed", on/off). New rows get their id from the server; turning one off hides it
  // without losing its history. Saved as one list.
  import { why } from '../src/api.js';
  import { loadChecks, saveChecks } from '../src/board_api.js';

  let { api, onclose, ondone } = $props();
  let list = $state([]);
  let err = $state('');
  let ready = $state(false);
  let label = $state('');

  $effect(() => {
    loadChecks(api).then((v) => ((list = v), (ready = true)), (e) => (err = why(e)));
  });
  const set = (i, k, v) => (list[i] = { ...list[i], [k]: v });
  function add() {
    const l = label.trim().slice(0, 40);
    if (!l) return (err = 'Name the check, like "Photo ID seen".');
    if (list.some((c) => c.label.toLowerCase() === l.toLowerCase())) return (err = 'There is already a check with that name.');
    list = [...list, { id: '', label: l, required: false, on: true }];
    label = ''; err = '';
  }
  async function save() {
    if (list.some((c) => !c.label.trim())) return (err = 'Every check needs a name.');
    try {
      await saveChecks(api, list.map(({ id, label: l, required, on }) => ({ ...(id ? { id } : {}), label: l.trim(), required, on })));
      ondone('Checks saved.');
    } catch (e) { err = why(e); }
  }
</script>

<li-modal open label="Edit checks" data-checks-editor onclose={onclose}>
  <div class="sheet">
    <h3>Checks on every trip</h3>
    {#if !ready && !err}<p class="muted">Loading checks…</p>{/if}
    <ul class="edit scroll" aria-label="Checks">
      {#each list as c, i (c.id || `new-${i}`)}
        <li data-check-row={c.id || `new-${i}`}>
          <li-input label="Name" data-field="label" value={c.label} onchange={(e) => set(i, 'label', e.detail?.value ?? '')}></li-input>
          <li-switch label="Required to confirm" data-field="required" checked={c.required} onchange={(e) => set(i, 'required', e.detail?.checked === true)}></li-switch>
          <li-switch label="Shown" data-field="on" checked={c.on} onchange={(e) => set(i, 'on', e.detail?.checked === true)}></li-switch>
        </li>
      {/each}
    </ul>
    <div class="bar">
      <li-input label="New check" data-field="new" value={label} onchange={(e) => (label = e.detail?.value ?? '')}></li-input>
      <li-button variant="secondary" data-act="add-check" onclick={add}>Add</li-button>
    </div>
    {#if err}<p class="err" role="alert">{err}</p>{/if}
    <li-button variant="primary" data-act="save-checks" disabled={!ready} onclick={save}>Save checks</li-button>
  </div>
</li-modal>
