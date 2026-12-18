<svelte:options
  customElement={{
    tag: 'li-time',
    shadow: 'open',
    props: {
      value: { type: 'String', reflect: true },
      step: { type: 'Number' },
      hour12: { type: 'Boolean' },
      disabled: { type: 'Boolean', reflect: true },
    },
    extend: kit(css, { form: true }),
  }}
/>

<script>
  // li-time: hour / minute (/ AM-PM) spinbuttons, no native time input. Up/Down step (minutes by
  // `step`) and wrap, PageUp/PageDown move 10 (hours: 6), Home/End jump to the ends, digits type.
  // Value is 24 h "HH:MM". `tz` (an IANA id) is shown and announced as text, never a picker.
  import { emit, formValue, kit } from '../src/host.js';
  import { zoneLabel } from '../src/dates.js';
  import css from './time.css?inline';

  let { value = '', name = '', label = '', step = 5, hour12 = false, tz = '', locale = '', disabled = false } = $props();
  const me = $host();
  const pad = (n) => String(n).padStart(2, '0');
  const m = $derived(/^([01]\d|2[0-3]):([0-5]\d)$/.exec(value || ''));
  const h = $derived(m ? +m[1] : null);
  const mi = $derived(m ? +m[2] : null);
  const inc = $derived(Number(step) > 0 && Number(step) < 60 ? Math.floor(Number(step)) : 5);
  const zone = $derived(zoneLabel(tz, locale));
  const h12 = (x) => (x % 12 === 0 ? 12 : x % 12);
  const pm = $derived((h ?? 0) >= 12);
  // [part, name, min, max, now, valuetext, shown]
  const segs = $derived([
    ['h', 'Hours', hour12 ? 1 : 0, hour12 ? 12 : 23, h === null ? null : hour12 ? h12(h) : h, h === null && 'blank', h === null ? '--' : pad(hour12 ? h12(h) : h)],
    ['m', 'Minutes', 0, 59, mi, mi === null && 'blank', mi === null ? '--' : pad(mi)],
    ...(hour12 ? [['p', 'AM or PM', 0, 1, +pm, pm ? 'PM' : 'AM', pm ? 'PM' : 'AM']] : []),
  ]);
  $effect(() => formValue(me, m ? value : null));

  function set(nh, nm) {
    const v = `${pad(((nh % 24) + 24) % 24)}:${pad(((nm % 60) + 60) % 60)}`;
    if (disabled || v === value) return;
    value = v;
    me.value = v;
    emit(me, 'change', { value: v, name, tz });
  }

  let typed = '', typedAt = 0;
  function digits(part, ch) {
    const now = Date.now();
    typed = now - typedAt > 1000 || typed.length >= 2 ? ch : typed + ch;
    typedAt = now;
    let n = +typed;
    if (part === 'h') {
      if (hour12) n = (n % 12) + ((h ?? 0) >= 12 ? 12 : 0);
      if (n < 24) set(n, mi ?? 0);
    } else if (n < 60) set(h ?? 0, n);
  }

  const keys = (part) => (e) => {
    if (disabled) return;
    const k = e.key;
    if (/^\d$/.test(k) && part !== 'p') return void (e.preventDefault(), digits(part, k));
    const H = h ?? 0, M = mi ?? 0;
    const d = { ArrowUp: 1, ArrowDown: -1, PageUp: 10, PageDown: -10 }[k];
    let to = null;
    if (part === 'h') {
      if (d) to = [H + (Math.abs(d) === 10 ? Math.sign(d) * 6 : d), M];
      else if (k === 'Home') to = [hour12 ? H - (H % 12) : 0, M];
      else if (k === 'End') to = [hour12 ? H - (H % 12) + 11 : 23, M];
    } else if (part === 'm') {
      if (d) to = [H, Math.abs(d) === 10 ? M + Math.sign(d) * 10 : M - (M % inc) + (d > 0 ? inc : M % inc ? 0 : -inc)];
      else if (k === 'Home') to = [H, 0];
      else if (k === 'End') to = [H, 60 - inc];
    } else {
      const pm = H >= 12;
      if (d || k === 'Home' || k === 'End' || /^[ap]$/i.test(k)) {
        const want = /^a$/i.test(k) || k === 'Home' ? false : /^p$/i.test(k) || k === 'End' ? true : !pm;
        to = [H + (want === pm ? 0 : pm ? -12 : 12), M];
      }
    }
    if (!to) return;
    e.preventDefault();
    set(...to);
  };
</script>

{#if label}<span id="l" class="label">{label}</span>{/if}
<div class="field" part="control" role="group" aria-labelledby={label ? 'l' : undefined} aria-describedby={zone ? 'z' : undefined}>
  {#each segs as g, i}
    {#if i === 1}<span class="sep" aria-hidden="true">:</span>{/if}
    <span
      data-focus={i ? undefined : ''}
      class="seg"
      role="spinbutton"
      tabindex={disabled ? -1 : 0}
      aria-label={g[1]}
      aria-valuemin={g[2]}
      aria-valuemax={g[3]}
      aria-valuenow={g[4] ?? undefined}
      aria-valuetext={g[5] || undefined}
      aria-disabled={disabled ? 'true' : undefined}
      onkeydown={keys(g[0])}
    >{g[6]}</span>
  {/each}
  {#if zone}<span id="z" class="zone" part="zone">{zone}</span>{/if}
</div>
