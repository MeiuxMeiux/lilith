<svelte:options customElement={{ tag: 'li-admin-dayof', shadow: 'open', extend: kit(css) }} />

<script>
  // li-admin-dayof (DD-09): the phone screen for a trip day. Big headcount tiles per leg (legs
  // come from the run's data, any count), kid chips (supervisor: tap = checked in for the picked
  // leg, allergy / paid / unmet-check badges, check-out sheet with pickup list + code pad), a red
  // incident button, sun (high-contrast) mode, and an offline queue: "n waiting to sync".
  import { onMount } from 'svelte';
  import { kit } from '../../../kit/src/host.js';
  import { today } from '../../../kit/src/dates.js';
  import { count, hm, inFor, loadManifest, loadRuns, op, why } from '../src/api.js';
  import { idbStore, queue } from '../src/queue.js';
  import Kids from './Kids.svelte';
  import CheckOut from './CheckOut.svelte';
  import Incident from './Incident.svelte';
  import css from './dayof.css?inline';

  let { api = null, now = today(), store = null } = $props();
  let list = $state([]);
  let runId = $state('');
  let m = $state(null);
  let leg = $state('');
  let sun = $state(false);
  let waiting = $state(0);
  let note = $state('');
  let err = $state('');
  let out = $state(null);
  let incident = $state(false);
  let ready = $state(false);
  let q = null;
  let st = null;
  const sup = $derived(m?.role === 'supervisor');
  const pickRuns = $derived(list.map((r) => ({ value: r.id, label: `${hm(r.starts, r.tz)} ${r.title}` })));

  async function open(id) {
    runId = id;
    try {
      m = await loadManifest(api, id);
      leg = m.legs.find((l) => l.id === leg)?.id ?? m.legs[0]?.id ?? '';
      err = '';
    } catch (e) { err = why(e); }
  }

  async function sync() {
    if (!q) return;
    const r = await q.flush();
    waiting = r.left;
    if (r.failed.length) err = `${r.failed.length} change${r.failed.length > 1 ? 's were' : ' was'} refused: ${why(r.failed[0])}`;
  }

  async function send(o, said) {
    await q.add(o);
    waiting = await q.size();
    note = said;
    sync();
  }

  const setCount = (l, n) => { l.counted = Math.max(0, n); send(op.count(runId, l.id, l.counted), `${l.label}: ${count(l)}`); };
  function toggle(kid) {
    const dir = kid.checks[leg] === 'in' ? 'clear' : 'in';
    if (dir === 'in') kid.checks[leg] = 'in'; else delete kid.checks[leg];
    send(op.check(runId, kid.id, leg, dir), `${kid.name} ${dir === 'in' ? 'checked in' : 'unchecked'}.`);
  }
  const report = (body) => { incident = false; send(op.incident(runId, { leg, ...body }), 'Incident logged. Call the office if anyone is hurt.'); };
  const released = (kid, who) => { kid.checks[leg] = 'out'; out = null; note = `${kid.name} went home with ${who}.`; };
  async function setSun(v) { sun = v; await st?.setMeta('sun', v); }

  onMount(() => {
    const on = () => sync();
    globalThis.addEventListener?.('online', on);
    (async () => {
      st = store ?? (await idbStore());
      q = await queue(st, api);
      sun = (await st.meta('sun')) === true;
      waiting = await q.size();
      try { list = await loadRuns(api, now); } catch (e) { err = why(e); }
      if (list[0]) await open(list[0].id);
      ready = true;
      sync();
    })();
    return () => globalThis.removeEventListener?.('online', on);
  });
</script>

<section class="day scroll" class:sun aria-labelledby="do-h">
  <header class="bar">
    <h2 id="do-h">{m?.run?.title ?? 'Trip day'}</h2>
    <li-toggle label="Sun mode" data-act="sun" pressed={sun} onchange={(e) => setSun(e.detail?.pressed === true)}>Sun</li-toggle>
  </header>
  <p class="sync" data-sync role="status">
    {#if waiting}{waiting} waiting to sync <li-button variant="secondary" data-act="sync" onclick={sync}>Sync now</li-button>{:else}All saved{/if}
  </p>
  {#if pickRuns.length > 1}
    <li-segmented label="Trip" data-field="run" value={runId} options={pickRuns} onchange={(e) => open(e.detail?.value)}></li-segmented>
  {/if}
  {#if err}<p class="err" role="alert">{err}</p>{/if}
  {#if note}<p class="ok" aria-live="polite" data-note>{note}</p>{/if}
  {#if m}
    <ul class="legs" aria-label="Headcount per leg">
      {#each m.legs as l (l.id)}
        <li class="tile" class:on={l.id === leg} data-leg={l.id}>
          <li-button variant="ghost" data-act="leg" pressed={l.id === leg} onclick={() => (leg = l.id)}>{l.label} {hm(l.at, m.run?.tz ?? 'UTC')}</li-button>
          <strong class="n" data-count>{count(l)}</strong>
          {#if sup}<span class="muted" data-in>{inFor(m.kids, l.id)} checked in</span>{/if}
          <span class="pm">
            <li-button variant="secondary" data-act="minus" aria-label="One fewer on {l.label}" onclick={() => setCount(l, l.counted - 1)}>−</li-button>
            <li-button variant="secondary" data-act="plus" aria-label="One more on {l.label}" onclick={() => setCount(l, l.counted + 1)}>+</li-button>
          </span>
        </li>
      {:else}
        <li class="muted">No legs set for this trip yet.</li>
      {/each}
    </ul>
    <Kids kids={m.kids} {leg} {sup} ontoggle={toggle} oncheckout={(k) => (out = k)} />
    {#if sup}
      <li-button class="sos" variant="danger" data-act="incident" onclick={() => (incident = true)}>Incident</li-button>
      {#if out}<CheckOut {api} run={runId} {leg} kid={out} ondone={released} onclose={() => (out = null)} />{/if}
      {#if incident}<Incident kids={m.kids} onsend={report} onclose={() => (incident = false)} />{/if}
    {/if}
  {:else if ready && !err}
    <p class="muted" data-empty>No trips for you today.</p>
  {:else if !err && api}
    <p class="muted">Loading today's trips…</p>
  {/if}
</section>
