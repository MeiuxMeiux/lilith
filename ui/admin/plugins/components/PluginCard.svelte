<svelte:options customElement={{ tag: 'li-plugin-card', shadow: 'open', extend: kit(css) }} />

<script>
  // li-plugin-card: one compiled plugin. The switch turns it on or off through the
  // endpoint (enable is an install, so the shell's step-up prompt may appear first; the
  // client retries once). A paid plugin asks before enabling and shows its budget at $0
  // plus what it would cost. Capabilities read as plain sentences; keys link to Keys.
  // Default grants show before the switch; any reaching past admin asks first (P11).
  import { tick } from 'svelte';
  import { emit, kit } from '../../../kit/src/host.js';
  import { costText, deps, money, toggle } from '../src/api.js';
  import { describeAll } from '../src/caps.js';
  import { grantText, grants, wide } from '../src/grants.js';
  import css from './plugins.css?inline';

  let { api = null, plugin = null, all = [] } = $props();
  const me = $host();
  let asking = $state(false);
  let busy = $state(false);
  let status = $state({ text: '', bad: false });
  let box = $state();
  const p = $derived(plugin);
  const caps = $derived(p ? describeAll(p) : []);
  const d = $derived(p ? deps(p, all) : { off: [], missing: [], users: [] });
  const cost = $derived(costText(p?.budget));
  const gives = $derived(p ? grants(p) : []);
  const reach = $derived(p ? wide(p) : []);
  const hid = $derived(`plugin-${p?.id}`);
  const say = (text, bad = false) => (status = { text, bad });

  async function apply(on) {
    busy = true;
    try {
      const next = await toggle(api, p, on, all);
      say(on ? `${p.name} is on.` : `${p.name} is off. Its data is kept, and turning it back on picks up where it left off.`);
      emit(me, 'plugin-changed', { plugin: next });
    } catch (e) {
      say(e.message, true);
    } finally {
      busy = false;
    }
  }

  async function flip(e) {
    const on = e.detail.checked;
    e.target.checked = p.enabled; // the server decides; the list refresh moves it
    if (busy) return;
    if (on && (p.budget || reach.length)) {
      asking = true;
      await tick();
      box?.focus();
      return;
    }
    await apply(on);
  }

  function answer(ok) {
    asking = false;
    if (ok) apply(true);
    else say(`${p.name} stays off.`);
  }
</script>

{#if p}
  <article class="card stack" aria-labelledby={hid} data-plugin={p.id}>
    <div class="head">
      <h3 id={hid}>{p.name}</h3>
      <span class="meta">{p.version ? `v${p.version}` : ''}{p.kind ? ` · ${p.kind}` : ''}</span>
      <li-switch label={`Enable ${p.name}`} checked={p.enabled} disabled={busy} onchange={flip}></li-switch>
    </div>
    <p class="note" data-state>{p.enabled ? 'On.' : 'Off. Its data is kept; nothing is deleted while a plugin is off.'}</p>
    {#if p.budget}
      <p class="paid" data-budget>Paid plugin. Budget: {money(p.budget.cap)}. {cost}</p>
    {/if}
    <h4>What it can do</h4>
    {#if caps.length}
      <ul class="list">{#each caps as c (c.cap)}<li data-cap={c.cap}>{c.text}</li>{/each}</ul>
    {:else}
      <p class="note">Nothing beyond showing up in this list.</p>
    {/if}
    {#if gives.length}
      <h4>Permissions it grants</h4>
      <ul class="list">{#each gives as g (g.id)}<li data-grant={g.id}>{grantText(g)}</li>{/each}</ul>
    {/if}
    {#if p.secrets.length}
      <h4>Keys it needs</h4>
      <ul class="list">
        {#each p.secrets as s (s.name)}
          <li>
            <span>{s.name}: {s.set ? 'set' : 'not set'}.</span>
            <a class="keys" href="#/p/keys" data-secret={s.name}>{s.set ? 'Replace' : 'Set'} {s.name} in Keys</a>
          </li>
        {/each}
      </ul>
    {/if}
    {#if p.requires.length}
      <p class="note" data-deps>Needs: {p.requires.join(', ')}.</p>
    {/if}
    {#if !p.enabled && d.off.length}<p class="hint" data-hint="off">Turn on {d.off.join(', ')} first.</p>{/if}
    {#if d.missing.length}<p class="hint" data-hint="missing">{d.missing.join(', ')} is not compiled into this product, so this plugin cannot run.</p>{/if}
    {#if p.enabled && d.users.length}<p class="hint" data-hint="users">{d.users.join(', ')} depends on this one; turn that off before this.</p>{/if}
    {#if asking}
      <!-- svelte-ignore a11y_no_noninteractive_element_interactions (Esc cancels the inline confirm) -->
      <div class="confirm stack" role="group" tabindex="-1" aria-labelledby={`${hid}-ask`} bind:this={box} onkeydown={(e) => e.key === 'Escape' && answer(false)}>
        <p id={`${hid}-ask`}><strong>Enable {p.name}{p.budget ? ` with a ${money(0)} budget` : ''}?</strong></p>
        {#if p.budget}<p class="note">{cost || 'This plugin can spend money.'} With the budget at {money(0)}, nothing paid runs until an owner raises it.</p>{/if}
        {#if reach.length}<p class="note" data-reach>Turning it on gives {reach.join(', ')} the permissions listed above. Roles and Permissions can take them back.</p>{/if}
        <div class="row">
          <li-button data-act="confirm" onclick={() => answer(true)}>{p.budget ? `Enable at ${money(0)} budget` : `Enable ${p.name}`}</li-button>
          <li-button data-act="cancel" variant="secondary" onclick={() => answer(false)}>Cancel</li-button>
        </div>
      </div>
    {/if}
    <p class={status.bad ? 'err' : 'note'} role="status" aria-live="polite">{status.text}</p>
  </article>
{/if}
