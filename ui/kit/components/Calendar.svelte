<svelte:options
  customElement={{
    tag: 'li-calendar',
    shadow: 'open',
    props: {
      value: { type: 'String', reflect: true },
      firstday: { type: 'Number' },
    },
    extend: kit(css, { form: true }),
  }}
/>

<script>
  // li-calendar: month grid (ARIA APG date grid, no native date input). Arrows move a day /
  // week, Home/End the week's ends, PageUp/PageDown a month (Shift: a year), Enter/Space pick.
  // `unavailable` days are skipped by focus but stay in the grid, announced as unavailable;
  // `busy` days are announced as busy and still pickable. Month changes speak in a live region.
  import { tick } from 'svelte';
  import { emit, formValue, kit } from '../src/host.js';
  import * as D from '../src/dates.js';
  import css from './calendar.css?inline';

  let { value = '', name = '', label = '', min = '', max = '', unavailable = '', busy = '', locale = '', firstday = 0 } = $props();
  const me = $host();
  const off = $derived(D.dayset(unavailable));
  const full = $derived(D.dayset(busy));
  const lo = $derived(D.parse(min) ? min : '');
  const hi = $derived(D.parse(max) ? max : '');
  const sel = $derived(D.parse(value) ? value : '');
  const out = (d) => (lo && d < lo) || (hi && d > hi);
  const blocked = (d) => out(d) || off.has(d);
  let focus = $state('');
  let said = $state('');
  $effect(() => {
    if (!focus) focus = sel || (lo && D.today() < lo ? lo : D.today());
  });
  const view = $derived(focus || D.today());
  const weeks = $derived(D.monthGrid(view, firstday % 7));
  const names = $derived(D.weekdays(locale, firstday % 7));
  const title = $derived(D.monthLabel(view, locale));
  $effect(() => formValue(me, sel || null));

  function aria(d) {
    const s = [D.longLabel(d, locale)];
    if (blocked(d)) s.push('unavailable');
    else if (full.has(d)) s.push('busy');
    return s.join(', ');
  }

  // Land on `to`; if blocked, keep walking a day at a time in `dir` (within a year), else stay.
  function land(to, dir) {
    for (let i = 0, d = to; i < 366; i++, d = D.addDays(d, dir)) {
      if ((lo && d < lo && dir < 0) || (hi && d > hi && dir > 0)) break;
      if (!blocked(d)) return d;
    }
    return focus;
  }

  async function go(to, dir) {
    const was = D.monthLabel(focus, locale);
    focus = land(to, dir);
    const now = D.monthLabel(focus, locale);
    if (now !== was) said = now;
    await tick();
    me.shadowRoot?.querySelector(`[data-d="${focus}"]`)?.focus();
  }

  function pick(d) {
    if (!d || blocked(d)) return;
    focus = d;
    said = `${D.longLabel(d, locale)} selected`;
    if (d === sel) return;
    value = d;
    me.value = d;
    emit(me, 'change', { value: d, name });
  }

  function onkeydown(e) {
    const k = e.key;
    const wd = (D.weekday(focus) - (firstday % 7) + 7) % 7;
    const moves = {
      ArrowLeft: [-1, -1], ArrowRight: [1, 1], ArrowUp: [-7, -1], ArrowDown: [7, 1],
      Home: [-wd, 1], End: [6 - wd, -1],
    };
    if (k === 'Enter' || k === ' ') return void (e.preventDefault(), pick(focus));
    if (k === 'PageUp' || k === 'PageDown') {
      e.preventDefault();
      const n = (k === 'PageUp' ? -1 : 1) * (e.shiftKey ? 12 : 1);
      return void go(D.addMonths(focus, n), n < 0 ? -1 : 1);
    }
    if (!moves[k]) return;
    e.preventDefault();
    go(D.addDays(focus, moves[k][0]), moves[k][1]);
  }
  const month = (n) => go(D.addMonths(focus, n), n);
</script>

{#if label}<span id="l" class="label">{label}</span>{/if}
<div class="head">
  <button type="button" class="nav" part="nav" aria-label="Previous month" onclick={() => month(-1)}>‹</button>
  <span id="t" class="title" part="title">{title}</span>
  <button type="button" class="nav" part="nav" aria-label="Next month" onclick={() => month(1)}>›</button>
</div>
<table role="grid" class="grid" part="grid" aria-labelledby={label ? 'l t' : 't'} {onkeydown}>
  <thead>
    <tr>{#each names as w}<th scope="col" abbr={w.long}>{w.short}</th>{/each}</tr>
  </thead>
  <tbody>
    {#each weeks as wk}
      <tr>
        {#each wk as d}
          {#if d}
            <!-- svelte-ignore a11y_click_events_have_key_events -->
            <td
              data-d={d}
              data-focus={d === focus ? '' : undefined}
              class="day"
              class:busy={full.has(d)}
              class:today={d === D.today()}
              tabindex={blocked(d) ? undefined : d === focus ? 0 : -1}
              aria-selected={d === sel ? 'true' : 'false'}
              aria-disabled={blocked(d) ? 'true' : undefined}
              aria-current={d === D.today() ? 'date' : undefined}
              aria-label={aria(d)}
              onclick={() => pick(d)}
            >{+d.slice(8)}</td>
          {:else}
            <td class="pad" aria-hidden="true"></td>
          {/if}
        {/each}
      </tr>
    {/each}
  </tbody>
</table>
<span class="sr" role="status" aria-live="polite">{said}</span>
