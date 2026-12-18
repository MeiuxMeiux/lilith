<script>
  // Move one trip (date, start, length) or, from Templates, bulk-edit future trips: Preview asks
  // the server which bookings it touches (no write), then "Move and tell N families" writes it
  // and notifies each guardian once (same notice path as a pickup change). `target` picks the
  // endpoint: a run (move) or a template (bulk; no date, applies from `from`).
  import { untrack } from 'svelte';
  import { bulk, hm, move, why, ymd } from '../src/api.js';

  let { api, run = null, template = null, now = '', ondone = () => {} } = $props();
  // Seeded once from the row (the form is re-created per open), then edited locally.
  const init = untrack(() => ({ date: run ? ymd(run.starts, run.tz) : now, start: run ? hm(run.starts, run.tz) : template?.start || '11:00', hours: String(run ? (run.ends - run.starts) / 3600000 : (template?.minutes || 240) / 60) }));
  let date = $state(init.date);
  let start = $state(init.start);
  let hours = $state(init.hours);
  let seen = $state(null);
  let error = $state('');
  let busy = $state(false);
  const minutes = () => Math.round(Number(hours) * 60);

  async function go(preview) {
    error = '';
    const m = minutes();
    if (!Number.isInteger(m) || m < 60 || m > 720 || m % 15) return (error = 'Length is 1 to 12 hours, in quarter hours (like 3, 4.5 or 5).');
    busy = true;
    try {
      const body = run ? { date, start, minutes: m, preview, notify: !preview } : { from: date, start, minutes: m, preview, notify: !preview };
      const v = run ? await move(api, run.id, body) : await bulk(api, template.id, body);
      if (preview) seen = { affected: Array.isArray(v?.affected) ? v.affected : [], runs: v?.runs ?? 1 };
      else { seen = null; ondone(`${run ? 'Trip moved' : `${v?.runs ?? 0} trips changed`}; ${v?.notified ?? 0} families told.`); }
    } catch (e) { error = why(e); } finally { busy = false; }
  }
</script>

<div class="sub" data-move={run ? run.id : template.id}>
  <li-date label={run ? 'New day' : 'Change trips from'} data-field="date" value={date} min={now} onchange={(e) => { date = e.detail?.value || date; seen = null; }}></li-date>
  <li-time label="Start" data-field="start" value={start} step={15} onchange={(e) => { start = e.detail?.value || start; seen = null; }}></li-time>
  <li-input label="Length, hours" data-field="hours" value={hours} onchange={(e) => { hours = e.detail?.value ?? ''; seen = null; }}></li-input>
  <li-button variant="ghost" data-act="preview" disabled={busy} onclick={() => go(true)}>Preview</li-button>
  {#if seen}
    <div class="preview" data-preview>
      <p>{run ? '' : `${seen.runs} future trips change. `}{seen.affected.length ? `${seen.affected.length} bookings are affected:` : 'No bookings are affected.'}</p>
      {#if seen.affected.length}
        <ul class="scroll">{#each seen.affected as a (a.booking)}<li>{a.guardian}{a.kids?.length ? `: ${a.kids.join(', ')}` : ''}</li>{/each}</ul>
      {/if}
      <li-button variant="primary" data-act="apply" disabled={busy} onclick={() => go(false)}>{seen.affected.length ? `${run ? 'Move' : 'Change'} and tell ${seen.affected.length} ${seen.affected.length === 1 ? 'family' : 'families'}` : run ? 'Move' : 'Change'}</li-button>
    </div>
  {/if}
  {#if error}<p class="err" role="alert">{error}</p>{/if}
</div>
