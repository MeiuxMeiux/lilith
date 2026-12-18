<svelte:options customElement={{ tag: 'li-funnel-view', shadow: 'open', extend: kit(css) }} />

<script>
  // li-funnel-view: one funnel as a step map (views, rate and reach per step; stacks on
  // narrow screens), each variant's words in li-funnel-words, Duplicate as B, go live
  // after a second click, and the leads (masked) with their status;
  // Export leads downloads full addresses as CSV after a passkey step-up.
  import { kit } from '../../../kit/src/host.js';
  import { detail, duplicate, exportLeads, goLive, KIND, leads as leadsOf, pct, save, setStatus, stats, STATUSES, why } from '../src/api.js';
  import './Words.svelte';
  import css from './funnels.css?inline';

  let { api = null, slug = '' } = $props();
  let f = $state(null);
  let nums = $state({ by: {}, leads: 0, conversion: 0 });
  let leads = $state(null); // null = role cannot see leads
  let editing = $state('');
  let asking = $state(false);
  let busy = $state(false);
  let status = $state({ text: '', bad: false });
  const say = (text, bad = false) => (status = { text, bad });
  const live = $derived(!!f?.steps.some((s) => s.variants.some((v) => v.state === 'live')));
  const WORD = { new: 'New', contacted: 'Contacted', won: 'Won', lost: 'Lost' };

  const load = async () => {
    try {
      f = await detail(api, slug);
      nums = await stats(api, slug).catch(() => nums);
      leads = await leadsOf(api, slug).catch(() => null);
    } catch (e) {
      say(why(e), true);
    }
  };
  $effect(() => {
    if (api && slug) load();
  });
  async function run(fn) {
    busy = true;
    try {
      say((await fn()) ?? '');
    } catch (e) {
      say(why(e), true);
    }
    busy = false;
  }
  const flip = (on) =>
    run(async () => {
      await goLive(api, slug, on);
      asking = false;
      await load();
      return on ? `${f.title} is live at /p/funnels/${slug}.` : `${f.title} is back to draft. Visitors see nothing.`;
    });
  const twin = (v) =>
    run(async () => {
      await duplicate(api, v.id);
      await load();
      return `Copied ${v.label} as a draft variant. Edit its words, then go live to test both.`;
    });
  const takeOut = () =>
    run(async () => {
      const { name, blob } = await exportLeads(api, slug);
      return save(blob, name) ? `Exported the leads as ${name}. It holds full addresses: keep it private.` : 'This window cannot save files.';
    });
  const move = (l, s) => run(async () => (await setStatus(api, l.id, s), (l.status = s), `Lead ${l.email} is ${WORD[s].toLowerCase()}.`));
</script>

<div class="stack" data-view={slug}>
  <div class="row">
    <li-button data-act="back" variant="secondary" onclick={() => $host().dispatchEvent(new CustomEvent('back'))}>All funnels</li-button>
    {#if f}<h3>{f.title}</h3><span class="chip" data-live={live}>{live ? 'Live' : 'Draft'}</span>{/if}
  </div>
  {#if f}
    <p class="note num" data-total>{nums.leads} {nums.leads === 1 ? 'lead' : 'leads'} in 30 days, {pct(nums.conversion)} of visitors. Address <code>/p/funnels/{slug}</code></p>
    <ol class="map" aria-label="Steps">
      {#each f.steps as s (s.id)}
        {@const n = nums.by[s.id] ?? { views: 0, rate: 0, reach: 0 }}
        <li class="card stack" data-step={s.pos}>
          <h4>{s.pos + 1}. {KIND[s.kind] ?? s.kind}</h4>
          <p class="note num">{n.views} views, {pct(n.reach)} reach{s.kind === 'capture' ? `, ${pct(n.rate)} sign up` : ''}</p>
          {#each s.variants as v (v.id)}
            <div class="stack" data-variant={v.label}>
              <p><strong>{v.label}</strong> <span class="chip" data-live={v.state === 'live'}>{v.state === 'live' ? 'Live' : 'Draft'}</span> {v.headline}</p>
              {#if editing === v.id}
                <li-funnel-words {api} variant={v} consent={s.kind === 'capture'} onsaved={() => ((editing = ''), load(), say('Words saved.'))} onclose={() => (editing = '')}></li-funnel-words>
              {:else}
                <div class="row">
                  <li-button data-act="edit" variant="secondary" disabled={busy} onclick={() => (editing = v.id)}>Edit words</li-button>
                  <li-button data-act="twin" variant="secondary" disabled={busy} onclick={() => twin(v)}>Duplicate as {String.fromCharCode(65 + s.variants.length)}</li-button>
                </div>
              {/if}
            </div>
          {/each}
        </li>
      {/each}
    </ol>
    <div class="row">
      {#if asking}
        <p class="note">Every variant goes live and visitors start seeing it now.</p>
        <li-button data-act="confirm" variant="primary" disabled={busy} onclick={() => flip(true)}>Yes, go live</li-button>
        <li-button data-act="keep" variant="secondary" disabled={busy} onclick={() => (asking = false)}>Not yet</li-button>
      {:else if live}
        <li-button data-act="offline" variant="secondary" disabled={busy} onclick={() => flip(false)}>Back to draft</li-button>
      {:else}
        <li-button data-act="live" variant="primary" disabled={busy} onclick={() => (asking = true)}>Go live</li-button>
      {/if}
    </div>
    {#if leads}
      <div class="row">
        <h4>Leads</h4>
        <li-button data-act="export" variant="secondary" disabled={busy || !leads.length} onclick={takeOut}>Export leads</li-button>
      </div>
      <ul class="stack" data-leads>
        {#each leads as l (l.id)}
          <li class="row" data-lead={l.id}>
            <code>{l.email}</code>
            <li-select label="Status" value={l.status} data-field="status" disabled={busy} onchange={(e) => e.detail?.value && e.detail.value !== l.status && move(l, e.detail.value)}>
              {#each STATUSES as st (st)}<li-option value={st}>{WORD[st]}</li-option>{/each}
            </li-select>
          </li>
        {:else}
          <li class="note" data-empty>No leads yet. They appear here once someone signs up.</li>
        {/each}
      </ul>
    {/if}
  {/if}
  <p class={status.bad ? 'err' : 'note'} role="status" aria-live="polite">{status.text}</p>
</div>
