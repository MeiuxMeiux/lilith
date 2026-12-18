<script>
  // One member's Edit (name, phone, tier), Archive and Restore. Archiving never deletes: the
  // member keeps their history but is no longer assigned or counted. When they are still on
  // an upcoming trip the result names the trips and any seats now over the crew cap.
  import { tick } from 'svelte';
  import { why } from '../src/api.js';
  import { archive, editMember } from '../src/edit.js';

  let { api, st, m, onchanged } = $props();
  let open = $state(false);
  let f = $state({ name: '', tier: 'adult', phone: '' });
  let busy = $state(false);
  let result = $state({ text: '', bad: false });
  let msg = $state(null);
  const tiers = $derived([
    { value: 'adult', label: st.tiers.adult },
    { value: 'junior', label: st.tiers.junior },
  ]);
  const start = () => ((f = { name: m.name, tier: m.tier, phone: m.phone }), (open = true));
  const warn = (trips) =>
    trips.map((t) => `${t.title} (${t.day})${t.overbooked ? `: ${t.overbooked} booked over the crew limit, nothing cancelled` : ''}`).join('; ');

  async function go(fn) {
    busy = true;
    try {
      result = await fn();
      onchanged();
    } catch (e) {
      result = { text: why(e), bad: true };
    }
    busy = false;
    await tick();
    msg?.focus();
  }
  const save = () => go(async () => (await editMember(api, m.id, f), (open = false), { text: `Saved ${f.name.trim()}.`, bad: false }));
  const flip = (on) =>
    go(async () => {
      const v = await archive(api, m.id, on);
      if (!on) return { text: `${m.name} is back on the roster.`, bad: false };
      const still = v.trips.length ? ` Still on ${warn(v.trips)}. Assign someone else.` : '';
      return { text: `${m.name} archived: not assigned or counted.${still}`, bad: v.trips.length > 0 };
    });
</script>

{#if open}
  <div class="stack" data-editform>
    <div class="row">
      <li-input label="Name" data-field="edit-name" value={f.name} onchange={(e) => (f.name = e.detail?.value ?? '')}></li-input>
      <li-input label="Phone" data-field="edit-phone" value={f.phone} onchange={(e) => (f.phone = e.detail?.value ?? '')}></li-input>
    </div>
    <li-segmented label="Tier" data-field="edit-tier" options={tiers} value={f.tier} onchange={(e) => (f.tier = e.detail?.value ?? 'adult')}></li-segmented>
    <div class="row">
      <li-button data-act="save-edit" disabled={busy} onclick={save}>Save</li-button>
      <li-button variant="ghost" data-act="cancel-edit" onclick={() => (open = false)}>Cancel</li-button>
    </div>
  </div>
{:else}
  <div class="row">
    {#if !m.archived}<li-button variant="ghost" data-act="edit" onclick={start}>Edit<span class="sr">{` ${m.name}`}</span></li-button>{/if}
    <li-button variant="ghost" data-act={m.archived ? 'restore' : 'archive'} disabled={busy} onclick={() => flip(!m.archived)}>{m.archived ? 'Restore' : 'Archive'}<span class="sr">{` ${m.name}`}</span></li-button>
  </div>
{/if}
<p class={result.bad ? 'err' : 'note'} role="status" tabindex="-1" bind:this={msg} data-edit-result>{result.text}</p>
