<script>
  // Member actions: ban (optional expiry), unban, shadow (optional expiry), unshadow. Each
  // asks the inline confirm (Act) with a reason first. The id may be prefilled from a
  // queue entry ("Act on author").
  import { sanction } from '../src/api.js';
  import Act from './Act.svelte';

  let { api, run, member = '', readonly = false } = $props();
  let id = $state('');
  let asking = $state('');
  let busy = $state(false);
  let error = $state('');
  let done = $state('');
  const ACTS = [
    ['ban', 'Ban', true, true],
    ['unban', 'Unban', false, false],
    ['shadow', 'Shadow-limit', true, true],
    ['unshadow', 'Lift shadow limit', false, false],
  ];
  const meta = (a) => ACTS.find((x) => x[0] === a) ?? ['', '', false, false];

  $effect(() => {
    if (member) id = member;
  });

  function ask(a) {
    done = '';
    error = id.trim() ? '' : 'Enter a member id first.';
    if (!error) asking = a;
  }

  async function submit(reason, days) {
    busy = true;
    const [act, verb, , timed] = meta(asking);
    const err = await run(() => sanction(api, id.trim(), act, reason, timed ? days : 0));
    busy = false;
    if (err === '') ((done = `${verb}: done for ${id.trim()}.`), (asking = ''));
    return err ?? '';
  }
</script>

<div class="card stack" data-part="members">
  <h3>Members</h3>
  {#if readonly}
    <p class="note">Read-only: member actions are off for your role.</p>
  {:else}
    <li-input label="Member id" data-field="member" value={id} error={error}
      oninput={(e) => ((id = e.currentTarget.value ?? ''), (error = ''), (asking = ''))}></li-input>
    {#if asking}
      <Act verb={meta(asking)[1]} what={`member ${id.trim()}`} danger={meta(asking)[2]} timed={meta(asking)[3]} {busy}
        onsubmit={submit} oncancel={() => (asking = '')} />
    {:else}
      <div class="row">
        {#each ACTS as [a, label, danger] (a)}
          <li-button data-act={a} variant={danger ? 'danger' : 'secondary'} onclick={() => ask(a)}>{label}</li-button>
        {/each}
      </div>
    {/if}
    <p class="note" data-done>{done}</p>
  {/if}
</div>
