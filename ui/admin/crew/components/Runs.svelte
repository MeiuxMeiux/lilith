<script>
  // Crew per run: who works it (role, tier), adults against the minimum, assign one more
  // (members whose cert ends by the run day are listed as blocked, with why) and remove.
  // Removing never cancels a seat: the server flags seats over the new cap. Runs short of
  // adults come first; "Needs adults" shows only those.
  import { tick } from 'svelte';
  import { assign, unassign, why } from '../src/api.js';
  import { blocker } from '../src/certs.js';
  import { assigned, order, ready, short } from '../src/filters.js';

  let { api, st, onchanged } = $props();
  let pick = $state({}); // run id -> { member, role }
  let busy = $state(false);
  let result = $state({ text: '', bad: false });
  let msg = $state(null);
  const byId = (id) => st.members.find((m) => m.id === id);
  let only = $state([]); // ['short'] = just the runs that need adults
  const need = $derived(order(st, true).length);
  const shown = $derived(order(st, only.includes('short')));
  const free = (r) => st.members.filter((m) => !m.archived && !r.crew.some((a) => a.member === m.id));
  const kind = (k) => st.kinds.find((x) => x.value === k)?.label ?? k;
  const blockedWhy = (m, r) => {
    const b = blocker(m, r.day);
    return b ? `${kind(b.kind)} ${b.expires ? `ends ${b.expires}` : 'has no expiry on file'}` : '';
  };
  const sel = (r) => pick[r.id] ?? { member: '', role: st.roles[0] };

  async function go(fn) {
    busy = true;
    try {
      result = { text: await fn(), bad: false };
      onchanged();
    } catch (e) {
      result = { text: why(e), bad: true };
    }
    busy = false;
    await tick();
    msg?.focus();
  }
  const add = (r) => go(async () => (await assign(api, r.id, sel(r).member, sel(r).role), (pick[r.id] = undefined), `${byId(sel(r).member)?.name ?? 'Member'} assigned to ${r.title}.`));
  const drop = (r, a) =>
    go(async () => {
      const v = await unassign(api, r.id, a.member);
      return `${byId(a.member)?.name ?? 'Member'} removed from ${r.title}.${v.overbooked ? ` ${v.overbooked} seats are now over capacity: flagged, nothing was cancelled.` : ''}`;
    });
</script>

{#if st.runs.length}
  <li-chip-picker label="Show only" data-field="need" options={[{ value: 'short', label: 'Needs adults', badge: String(need) }]} value={only} onchange={(e) => (only = e.detail?.value ?? [])}></li-chip-picker>
{/if}
<ul class="rows" data-runs>
  {#each shown as r (r.id)}
    {@const s = sel(r)}
    <li class="card stack" data-run={r.id}>
      <div class="head">
        <h3 class="grow">{r.title}</h3>
        <span class="note">{r.day}</span>
        {#if r.min}<span class="chip {short(r, st) ? 'expired' : 'ok'}" data-adults>{ready(r, st)} of {r.min} adults</span>{/if}
      </div>
      {#if r.min && assigned(r, st) > ready(r, st)}<p class="note lock" data-unfit>{assigned(r, st) - ready(r, st)} assigned but not counted: certificates do not cover this day.</p>{/if}
      <ul class="rows" data-crew>
        {#each r.crew as a (a.member)}
          <li class="line" data-assigned={a.member}>
            <span class="grow">{byId(a.member)?.name ?? a.member} <span class="note">{a.role}</span></span>
            <li-button variant="ghost" data-act="unassign" disabled={busy} onclick={() => drop(r, a)}>Remove<span class="sr">{` ${byId(a.member)?.name ?? a.member}`}</span></li-button>
          </li>
        {:else}
          <li class="note">Nobody assigned yet.</li>
        {/each}
      </ul>
      <div class="row" data-assign>
        <li-select label="Member" data-field="member" value={s.member} placeholder="Pick a member" onchange={(e) => (pick[r.id] = { ...s, member: e.detail?.value ?? '' })}>
          {#each free(r) as m (m.id)}<li-option value={m.id}>{m.name}{blockedWhy(m, r) ? ` (blocked: ${blockedWhy(m, r)})` : ''}</li-option>{/each}
        </li-select>
        <li-select label="Role" data-field="role" value={s.role} onchange={(e) => (pick[r.id] = { ...s, role: e.detail?.value ?? st.roles[0] })}>
          {#each st.roles as ro (ro)}<li-option value={ro}>{ro}</li-option>{/each}
        </li-select>
        <li-button data-act="assign" disabled={busy || !s.member || !!(byId(s.member) && blockedWhy(byId(s.member), r))} onclick={() => add(r)}>Assign</li-button>
      </div>
      {#if s.member && byId(s.member) && blockedWhy(byId(s.member), r)}<p class="note lock" data-blocked>Not assignable: {blockedWhy(byId(s.member), r)}, on or before this run.</p>{/if}
    </li>
  {:else}
    <li class="note" data-empty>{st.runs.length ? 'Every run has enough adults.' : 'No open runs.'}</li>
  {/each}
</ul>
<p class={result.bad ? 'err' : 'note'} role="status" tabindex="-1" bind:this={msg} data-result>{result.text}</p>
