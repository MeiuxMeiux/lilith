<script>
  // Versions of one doc: newest first, the live one marked; Diff shows the change from the
  // version before; "Start from" copies a text into the editor. The editor saves a NEW draft
  // (insert-only) with its expiry (valid days or a season end day). Publish asks for a passkey.
  import { draft, live, publish, why } from '../src/api.js';
  import { changed, diff } from '../src/diff.js';

  let { api, stepUp, doc, now, ondone = () => {} } = $props();
  const cur = $derived(live(doc));
  let body = $state(live(doc)?.body ?? doc.versions[0]?.body ?? '');
  let kind = $state(live(doc)?.seasonEnd ? 'season' : 'days');
  let days = $state(String(live(doc)?.days || 365));
  let end = $state(live(doc)?.seasonEnd || '');
  let shown = $state(0);
  let busy = $state(false);
  let note = $state('');
  let error = $state('');
  const KINDS = [{ value: 'days', label: 'Valid for days' }, { value: 'season', label: 'Until season end' }];
  const prev = (n) => doc.versions.find((x) => x.n < n);
  const rows = $derived(shown ? diff(prev(shown)?.body ?? '', doc.versions.find((x) => x.n === shown)?.body ?? '') : []);
  const exp = (v) => (v.seasonEnd ? `until ${v.seasonEnd}` : v.days ? `${v.days} days` : '');

  async function run(fn, ok) {
    busy = true; error = ''; note = '';
    try { await fn(); note = ok; ondone(); } catch (e) { error = why(e); } finally { busy = false; }
  }
  const save = () => run(() => draft(api, doc.id, body, { kind, days, end }), 'Draft saved as a new version.');
  const pub = (n) => run(() => publish(api, doc.id, n, stepUp), `Version ${n} is live.`);
</script>

<div class="versions" data-view="versions">
  <ul class="rows" aria-label="Versions">
    {#each doc.versions as v (v.n)}
      <li data-version={v.n}>
        <span class="k">v{v.n}</span>
        <span class="muted">{v.published ? `published ${v.published.slice(0, 10)}` : 'draft'}{cur?.n === v.n ? ' (live)' : ''}, {exp(v)}, {v.sha}</span>
        <span class="acts">
          {#if prev(v.n)}<li-button variant="ghost" data-act="diff" pressed={shown === v.n} onclick={() => (shown = shown === v.n ? 0 : v.n)}>Diff</li-button>{/if}
          <li-button variant="ghost" data-act="copy" onclick={() => (body = v.body)}>Start from</li-button>
          {#if !v.published && (!cur || v.n > cur.n)}<li-button variant="primary" data-act="publish" disabled={busy} onclick={() => pub(v.n)}>Publish</li-button>{/if}
        </span>
      </li>
    {/each}
  </ul>
  {#if shown}
    <div class="diff scroll" role="table" aria-label={`Changes in v${shown}: ${changed(rows)} lines`} data-diff={shown}>
      {#each rows as r, i (i)}
        <div role="row" class={r.op === '+' ? 'add' : r.op === '-' ? 'del' : 'same'}><span role="cell" class="op" aria-label={r.op === '+' ? 'added' : r.op === '-' ? 'removed' : 'same'}>{r.op}</span><span role="cell">{r.text}</span></div>
      {/each}
    </div>
  {/if}
  <div class="editor">
    <label for="wv-body">New version text (Markdown)</label>
    <textarea id="wv-body" class="scroll" rows="12" bind:value={body} aria-describedby="wv-body-h"></textarea>
    <p id="wv-body-h" class="muted">Saving makes a new draft; signed versions are never changed. Mark a clause for initials with a line starting “[initials]”.</p>
    <li-segmented label="Expiry" data-field="kind" value={kind} options={KINDS} onchange={(e) => (kind = e.detail?.value ?? 'days')}></li-segmented>
    {#if kind === 'season'}
      <li-date label="Season ends" data-field="end" value={end} min={now} onchange={(e) => (end = e.detail?.value ?? '')}></li-date>
    {:else}
      <li-input label="Valid days" data-field="days" value={days} onchange={(e) => (days = e.detail?.value ?? '')}></li-input>
    {/if}
    <div class="row"><li-button data-act="save" disabled={busy} onclick={save}>Save draft</li-button></div>
  </div>
  {#if error}<p class="err" role="alert">{error}</p>{/if}
  {#if note}<p class="ok" role="status">{note}</p>{/if}
</div>
