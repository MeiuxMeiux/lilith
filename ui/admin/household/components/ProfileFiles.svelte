<script>
  // Private profile files: pick what the file is (photo, ID, document), drop or browse it in
  // (li-file-drop; the native input stays inside the kit). Kid photos need the parent's
  // consent on file. Open asks the server for a short-lived link; each open is logged.
  import { ACCEPT, FILE_MAX, open, size, upload, why } from '../src/profile_api.js';

  let { api, p, show, onadd } = $props();
  let kind = $state('doc');
  let busy = $state(false);
  let error = $state('');
  let note = $state('');
  const kinds = $derived([
    { value: 'doc', label: 'Document' }, { value: 'id', label: 'ID' },
    { value: 'photo', label: 'Photo', disabled: p.kind === 'kid' && !p.consent },
  ]);
  const NAMES = { doc: 'Document', id: 'ID', photo: 'Photo' };

  async function take(e) {
    const { files = [], rejected = [] } = e.detail ?? {};
    const errs = rejected.map((r) => `${r.name}: ${r.reason}`);
    busy = true;
    for (const f of files) {
      try {
        onadd?.(await upload(api, p, f, kind));
      } catch (x) { errs.push(`${f.name}: ${why(x)}`); }
    }
    busy = false;
    error = errs.join('; ');
  }
  async function view(f) {
    try {
      const v = await open(api, p.kind, p.id, f.id);
      note = `Opened ${f.name}; logged${v.at ? ` at ${v.at}` : ''}.`;
      error = '';
      show?.(v.url);
    } catch (x) { error = why(x); }
  }
</script>

<div class="stack" data-files>
  <li-segmented label="File is a" data-field="file-kind" options={kinds} value={kind} onchange={(e) => (kind = e.detail?.value ?? 'doc')}></li-segmented>
  {#if p.kind === 'kid' && !p.consent}<p class="muted" data-no-consent>Kid photos need the parent's consent first (they give it from their account page).</p>{/if}
  <li-file-drop accept={ACCEPT} max-size={FILE_MAX} multiple disabled={busy} label="Drop files here or press Enter to browse (JPEG, PNG, WebP, PDF, 8 MB)" onfiles={take}></li-file-drop>
  {#if error}<p class="err" role="alert" data-files-err>{error}</p>{/if}
  {#if note}<p class="muted" role="status" data-opened>{note}</p>{/if}
  {#if !p.files.length}
    <p class="muted" data-empty>No files yet.</p>
  {:else}
    <ul class="rows scroll" aria-label="Files">
      {#each p.files as f (f.id)}
        <li class="item row" data-file={f.id}>
          <span class="k">{f.name}</span>
          <span class="chip">{NAMES[f.kind]}</span>
          <span class="muted">{f.size ? size(f.size) : ''}{f.by ? ` by ${f.by}` : ''}{f.at ? `, ${f.at.slice(0, 10)}` : ''}</span>
          <li-button class="acts" data-act="open" variant="secondary" onclick={() => view(f)}>Open</li-button>
        </li>
      {/each}
    </ul>
  {/if}
</div>
