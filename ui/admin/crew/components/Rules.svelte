<script>
  // Crew rules an owner changes without a developer: kids per adult, kids per junior, the
  // minimum adults on every trip, tier names, certificate kinds (and which every adult must
  // hold) and roles. Checked here and again by the server; a refused save writes nothing.
  import { tick } from 'svelte';
  import { why } from '../src/api.js';
  import { getRules, saveRules } from '../src/edit.js';

  let { api, onchanged } = $props();
  let f = $state(null);
  let busy = $state(false);
  let result = $state({ text: '', bad: false });
  let msg = $state(null);
  const nums = [
    { key: 'ratio', label: 'Kids per adult' },
    { key: 'junior_weight', label: 'Kids per junior (0 = juniors only help)' },
    { key: 'min_adults', label: 'Minimum adults on every trip' },
  ];
  const v = (e) => e.detail?.value ?? '';

  $effect(() => {
    if (api) getRules(api).then((r) => (f = r), (e) => (result = { text: why(e), bad: true }));
  });

  async function save() {
    busy = true;
    try {
      f = await saveRules(api, f);
      result = { text: 'Rules saved. Trip limits follow them now.', bad: false };
      onchanged();
    } catch (e) {
      result = { text: e?.status === 422 ? 'The server refused those rules; nothing was saved.' : why(e), bad: true };
    }
    busy = false;
    await tick();
    msg?.focus();
  }
</script>

{#if f}
  <div class="card stack" data-rules>
    <h3>Ratio</h3>
    <div class="row">
      {#each nums as n (n.key)}
        <li-input label={n.label} data-field={n.key} value={f[n.key]} onchange={(e) => (f[n.key] = v(e))}></li-input>
      {/each}
    </div>
    <h3>Tier names</h3>
    <div class="row">
      <li-input label="Adult tier" data-field="tier_adult" value={f.tier_adult} onchange={(e) => (f.tier_adult = v(e))}></li-input>
      <li-input label="Junior tier" data-field="tier_junior" value={f.tier_junior} onchange={(e) => (f.tier_junior = v(e))}></li-input>
    </div>
    <h3>Certificates</h3>
    <ul class="rows" data-kinds>
      {#each f.kinds as k, i (i)}
        <li class="row" data-kind={i}>
          <li-input label="Code" data-field="kind" value={k.kind} onchange={(e) => (k.kind = v(e))}></li-input>
          <li-input label="Name" data-field="label" value={k.label} onchange={(e) => (k.label = v(e))}></li-input>
          <li-switch label="Every adult needs it" data-field="required" checked={k.required} onchange={(e) => (k.required = e.detail?.checked === true)}></li-switch>
          <li-button variant="ghost" data-act="drop-kind" onclick={() => f.kinds.splice(i, 1)}>Remove<span class="sr">{` ${k.label}`}</span></li-button>
        </li>
      {/each}
    </ul>
    <li-button variant="secondary" data-act="add-kind" onclick={() => f.kinds.push({ kind: '', label: '', required: false })}>Add a certificate</li-button>
    <h3>Roles</h3>
    <li-input label="Roles, separated by commas" data-field="roles" value={f.roles} onchange={(e) => (f.roles = v(e))}></li-input>
    <li-button data-act="save-rules" disabled={busy} onclick={save}>Save rules</li-button>
  </div>
{:else if !result.text}
  <p class="note">Loading the rules.</p>
{/if}
<p class={result.bad ? 'err' : 'note'} role="status" tabindex="-1" bind:this={msg} data-rules-result>{result.text}</p>
