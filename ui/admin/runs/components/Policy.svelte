<svelte:options customElement={{ tag: 'li-runs-policy', shadow: 'open', extend: kit(css) }} />

<script>
  // li-runs-policy (DD-35 over DD-34): cancel + credit rules as admin data. Saving makes a new
  // unpublished version (parents never see a draft); Publish (passkey step-up) makes it the one
  // shown at checkout, and every booking records the version its parent accepted.
  import { kit } from '../../../kit/src/host.js';
  import { why } from '../src/api.js';
  import { checkPolicy, EARLY, LATE, loadPolicy, NOSHOW, publishPolicy, savePolicy } from '../src/board_api.js';
  import css from './board.css?inline';

  const askStepUp = async () => (await document.querySelector('li-step-up')?.ask?.()) === true;
  let { api = null, stepUp = askStepUp } = $props();
  let p = $state(null);
  let f = $state({});
  let bad = $state({});
  let error = $state('');
  let note = $state('');

  const fill = (v) => { p = v; f = { ...v.rules, cutoff_hours: String(v.rules.cutoff_hours), credit_months: String(v.rules.credit_months), text: v.text }; };
  $effect(() => {
    if (api) loadPolicy(api).then(fill, (e) => (error = why(e)));
  });
  const set = (k) => (e) => (f[k] = e.detail?.value ?? '');
  async function save() {
    const c = checkPolicy(f);
    bad = c.err || {};
    if (c.err) return;
    try { fill(await savePolicy(api, c.body)); note = `Saved as version ${p.version} (not shown to parents until published).`; error = ''; } catch (e) { error = why(e); }
  }
  async function publish() {
    try { fill(await publishPolicy(api, p.version, stepUp)); note = `Version ${p.version} is live at checkout.`; error = ''; } catch (e) { error = why(e); }
  }
  const when = (ms) => (ms ? new Intl.DateTimeFormat('en-US', { month: 'short', day: 'numeric', year: 'numeric' }).format(ms) : '');
</script>

<section class="board scroll" aria-labelledby="pl-h" data-policy>
  <h2 id="pl-h">Cancel and credit policy</h2>
  {#if !p && !error}<p class="muted">Loading the policy…</p>{/if}
  {#if p}
    <p class="muted" data-live={p.published}>Version {p.version || 'none yet'}: {p.published ? 'live at checkout' : 'draft, hidden from parents'}.</p>
    <div class="form">
      <li-input label="Cutoff, hours before the trip" data-field="cutoff_hours" value={f.cutoff_hours} error={bad.cutoff_hours || ''} onchange={set('cutoff_hours')}></li-input>
      <li-segmented label="Parent cancels before the cutoff" data-field="early" value={f.early} options={EARLY} onchange={set('early')}></li-segmented>
      <li-segmented label="Parent cancels after the cutoff" data-field="late" value={f.late} options={LATE} onchange={set('late')}></li-segmented>
      <li-segmented label="No-show" data-field="no_show" value={f.no_show} options={NOSHOW} onchange={set('no_show')}></li-segmented>
      <li-input label="Credit expires after, months" data-field="credit_months" value={f.credit_months} error={bad.credit_months || ''} onchange={set('credit_months')}></li-input>
      <p class="muted">When we cancel a trip, every seat gets a rain check: credit for any future trip, or a full refund on request.</p>
      <li-input label="Policy text parents see at checkout" data-field="text" hint="One paragraph; it is shown as written." value={f.text} error={bad.text || ''} onchange={set('text')}></li-input>
    </div>
    <div class="bar">
      <li-button variant="primary" data-act="save-policy" onclick={save}>Save as new version</li-button>
      {#if p.version && !p.published}<li-button variant="secondary" data-act="publish" onclick={publish}>Publish version {p.version}</li-button>{/if}
    </div>
    {#if p.versions.length}
      <ul class="next scroll" aria-label="Versions" data-versions>
        {#each p.versions as v (v.version)}<li>Version {v.version}, {when(v.at)}{v.by ? ` by ${v.by}` : ''}{v.published ? ' (live)' : ''}</li>{/each}
      </ul>
    {/if}
  {/if}
  {#if error}<p class="err" role="alert">{error}</p>{/if}
  {#if note}<p class="ok" role="status">{note}</p>{/if}
</section>
