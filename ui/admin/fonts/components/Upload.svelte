<svelte:options customElement={{ tag: 'li-font-upload', shadow: 'open', extend: kit(css) }} />

<script>
  // li-font-upload: upload your own font file. The file is typed by its first bytes (woff2,
  // TTF, OTF), capped in size, and needs a licence note. Conversion to woff2 and subsetting
  // happen on the server; the POST goes through the shell's admin client (`api`, CSRF and
  // step-up prompt + one retry included). A full quota (507) is a form alert. Field errors
  // are announced inline (li-input error = role=alert).
  import { emit, kit } from '../../../kit/src/host.js';
  import { MAX_FONT, checkFont } from '../src/sniff.js';
  import { LICENCES, upload } from '../src/upload.js';
  import css from './fonts.css?inline';

  let { api = null } = $props();
  const me = $host();
  let file = $state(null);
  let meta = $state({ family: '', licence: '', licenceText: '' });
  let errors = $state({});
  let status = $state({ text: '', bad: false });
  let busy = $state(false);

  async function onfiles(e) {
    const f = e.detail.files[0] ?? null;
    file = null;
    const c = f ? await checkFont(f) : { error: 'That file was not accepted.' };
    errors = { ...errors, file: c.error ?? '' };
    if (!c.error) file = f;
  }

  const set = (k) => (e) => {
    meta = { ...meta, [k]: e.detail.value };
    errors = { ...errors, [k]: '' };
  };

  async function submit() {
    busy = true;
    status = { text: '', bad: false };
    try {
      const r = await upload(api, file, meta);
      if (r.errors) {
        errors = r.errors;
        status = r.errors.form ? { text: '', bad: false } : { text: 'Fix the highlighted fields, then upload again.', bad: true };
        return;
      }
      errors = {};
      status = { text: `${meta.family} uploaded. The server converts it to woff2 and subsets it; it appears in the picker when ready.`, bad: false };
      emit(me, 'uploaded', r.result ?? { family: meta.family });
    } catch (e) {
      status = { text: e?.message || 'The upload failed.', bad: true };
    } finally {
      busy = false;
    }
  }
</script>

<section class="stack" aria-labelledby="uh">
  <h3 id="uh">Upload a font</h3>
  <p class="note">Accepts woff2, TTF or OTF up to {MAX_FONT / 1024 / 1024} MB, checked by file contents. The server converts it to woff2 and subsets it; fonts are always served from this site.</p>
  <li-file-drop max-size={MAX_FONT} label="Drop a font file here or press Enter to browse" onfiles={onfiles}></li-file-drop>
  {#if errors.file}<p class="err" role="alert" data-error="file">{errors.file}</p>{/if}
  <li-input label="Family name" required value={meta.family} error={errors.family ?? ''} onchange={set('family')}></li-input>
  <li-select label="Licence" required value={meta.licence} onchange={set('licence')}>
    {#each LICENCES as [k, label] (k)}<li-option value={k}>{label}</li-option>{/each}
  </li-select>
  {#if errors.licence}<p class="err" role="alert" data-error="licence">{errors.licence}</p>{/if}
  <li-input label="Licence note" required hint="The licence text, or where it grants web embedding." value={meta.licenceText} error={errors.licenceText ?? ''} onchange={set('licenceText')}></li-input>
  {#if errors.form}<p class="err" role="alert" data-error="form">{errors.form}</p>{/if}
  <li-button disabled={busy} onclick={submit}>Upload font</li-button>
  <p class={status.bad ? 'warn' : 'note'} role="status" aria-live="polite">{status.text}</p>
</section>
