<script>
  // Add/edit one season: name, start/end month + day (li-select), banner with a counter,
  // and per-token overrides (Colors). A 422 from the server shows beside the field it
  // names: overlap at the dates, a failing contrast pair at that variant's colours, cap or
  // other refusals at Save. The id is a slug of the name for a new season, kept on edit.
  import { tick, untrack } from 'svelte';
  import { BANNER_MAX } from '../src/api.js';
  import { MONTHS, days, slug } from '../src/words.js';
  import Colors from './Colors.svelte';

  let { season, taken = [], err = null, busy = false, onsave, oncancel } = $props();
  const first = untrack(() => season); // the form edits its own copy, opened once
  let s = $state(first);
  let box = $state(null);
  const fresh = !first.id;
  const count = $derived([...(s.banner ?? '')].length); // chars, as the server counts
  const long = $derived(count > BANNER_MAX);
  const named = $derived(s.name.trim().length > 0);
  const near = (at) => (err?.at === at ? err.text : '');
  let sent = $state(first.id); // the id last submitted (a new season's slug)
  const contrast = $derived(err?.at === 'contrast' && err.season === sent ? err : null);

  tick().then(() => box?.querySelector('li-input[data-field="name"]')?.focus?.());

  function pick(key, part, v) {
    const n = Number(v);
    if (!Number.isInteger(n)) return;
    s[key] = { ...s[key], [part]: n };
    const max = days(s[key].month).length;
    if (s[key].day > max) s[key] = { ...s[key], day: max };
  }

  function submit() {
    const out = $state.snapshot(s);
    out.name = out.name.trim();
    out.banner = (out.banner ?? '').trim() || null;
    if (fresh) out.id = slug(out.name, taken);
    sent = out.id;
    onsave(out);
  }
</script>

<div class="card stack" bind:this={box} data-form>
  <h3>{fresh ? 'New season' : `Edit ${first.name}`}</h3>
  <li-input label="Name" data-field="name" value={s.name} oninput={(e) => (s.name = e.currentTarget.value ?? '')}></li-input>
  {#each [['start', 'Starts'], ['end', 'Ends']] as [key, label] (key)}
    <div class="row" data-when={key}>
      <li-select label={`${label}: month`} data-field={`${key}-month`} value={String(s[key].month)} onchange={(e) => pick(key, 'month', e.detail?.value)}>
        {#each MONTHS as m, i (m)}<li-option value={String(i + 1)}>{m}</li-option>{/each}
      </li-select>
      <li-select label={`${label}: day`} data-field={`${key}-day`} value={String(s[key].day)} onchange={(e) => pick(key, 'day', e.detail?.value)}>
        {#each days(s[key].month) as d (d)}<li-option value={String(d)}>{d}</li-option>{/each}
      </li-select>
    </div>
  {/each}
  {#if near('overlap')}<p class="err" role="alert" data-err="overlap">{near('overlap')}</p>{/if}
  <li-input label="Banner (optional)" data-field="banner" value={s.banner ?? ''} error={long ? `At most ${BANNER_MAX} characters.` : ''}
    oninput={(e) => (s.banner = e.currentTarget.value ?? '')}></li-input>
  <span class={long ? 'err' : 'note'} data-count aria-live="polite">{count}/{BANNER_MAX}</span>
  <Colors bind:dark={s.dark} bind:light={s.light} {contrast} />
  <div class="row">
    <li-button variant="primary" data-act="save" disabled={busy || long || !named} onclick={submit}>Save</li-button>
    <li-button variant="secondary" data-act="cancel" disabled={busy} onclick={oncancel}>Cancel</li-button>
  </div>
  {#if near('cap') || near('invalid')}<p class="err" role="alert" data-err={err.at}>{err.text}</p>{/if}
</div>
