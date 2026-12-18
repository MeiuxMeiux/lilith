<script>
  // BulkMeta: credit, licence and consent for every ticked item in one save. Blank fields
  // (and "Leave as is") change nothing; alt text and focal points are always kept. Items
  // save one at a time, and each refusal is named (a generated image of a person is refused).
  import { CONSENTS } from '../src/api.js';
  import { blank, bulkMeta, name } from '../src/filters.js';
  import { CONSENT, why } from '../src/library.js';

  let { api = null, picked = [], onend, ondenied } = $props();
  let p = $state({ credit: '', licence: '', consent: '' });
  let busy = $state(false);
  let ok = $state('');
  let bad = $state([]);
  const n = $derived(picked.length);
  const plural = (k) => `${k} item${k === 1 ? '' : 's'}`;

  async function go() {
    busy = true;
    ok = '';
    bad = [];
    try {
      const r = await bulkMeta(api, picked, $state.snapshot(p));
      ok = r.saved.length ? `Saved details on ${plural(r.saved.length)}.` : 'Nothing saved.';
      bad = r.failed.map((f) => `${name(f.i)}: ${why(f.err)}`);
      if (!bad.length) p = { credit: '', licence: '', consent: '' };
      await onend?.(r);
    } catch (e) {
      bad = [why(e)];
      if (e?.status === 403) ondenied?.(e);
    } finally {
      busy = false;
    }
  }
</script>

{#if n}
  <div class="card stack" role="group" aria-label="Details for selected items" data-bulk>
    <h3>Details for {plural(n)}</h3>
    <p class="note">Blank fields stay as they are. Alt text and focal points are never changed here.</p>
    <li-input label="Credit" data-field="bulk-credit" value={p.credit} oninput={(e) => (p.credit = e.currentTarget.value ?? '')}></li-input>
    <li-input label="Licence" data-field="bulk-licence" value={p.licence} oninput={(e) => (p.licence = e.currentTarget.value ?? '')}></li-input>
    <li-select label="Consent" data-field="bulk-consent" value={p.consent} onchange={(e) => (p.consent = e.detail?.value ?? '')}>
      <li-option value="">Leave as is</li-option>
      {#each CONSENTS as c (c)}<li-option value={c}>{CONSENT[c]}</li-option>{/each}
    </li-select>
    <li-button data-act="bulk-save" disabled={busy || blank(p)} onclick={go}>Save details on {plural(n)}</li-button>
  </div>
{/if}
<p class="note" role="status" data-bulk-done>{ok}</p>
{#if bad.length}<ul class="err rows" role="alert" data-bulk-failed>{#each bad as b, i (i)}<li>{b}</li>{/each}</ul>{/if}
