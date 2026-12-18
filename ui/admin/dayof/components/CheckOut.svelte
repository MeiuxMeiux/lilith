<script>
  // Check-out sheet: pick who is collecting (only listed pickup persons), they read their code,
  // the supervisor types it on the pad. Online only: the code is sent once, never queued or
  // stored, and cleared after every try. A wrong code is refused (and audited) by the server.
  import { checkout, why } from '../src/api.js';
  import KeyPad from './KeyPad.svelte';
  let { api, run = '', leg = '', kid, ondone, onclose } = $props();
  let who = $state(kid.pickups.length === 1 ? kid.pickups[0].id : '');
  let code = $state('');
  let err = $state('');
  let busy = $state(false);
  const person = $derived(kid.pickups.find((p) => p.id === who));
  const key = globalThis.crypto?.randomUUID?.() ?? `${Date.now()}`;

  async function go() {
    if (!person) return (err = 'Pick who is collecting.');
    if (code.length < 4) return (err = 'Type the whole code.');
    busy = true;
    try {
      await checkout(api, run, { dependent: kid.id, leg, pickup: person.id, code, key });
      ondone(kid, person.name);
    } catch (e) {
      err = why(e);
    } finally {
      code = '';
      busy = false;
    }
  }
</script>

<li-modal open label="Check out {kid.name}" data-sheet onclose={onclose}>
  <div class="sheet">
    {#if kid.pickups.length}
      <ul class="who" aria-label="Who is collecting">
        {#each kid.pickups as p (p.id)}
          <li><li-button variant="secondary" data-pickup={p.id} pressed={who === p.id} onclick={() => ((who = p.id), (err = ''))}>{p.name}{p.relation ? `, ${p.relation}` : ''}</li-button></li>
        {/each}
      </ul>
      <KeyPad bind:value={code} />
      {#if err}<p class="err" role="alert">{err}</p>{/if}
      <li-button data-act="release" disabled={busy} onclick={go}>{person ? `Release to ${person.name}` : 'Release'}</li-button>
    {:else}
      <p class="err" role="alert">No pickup person on file. Keep {kid.name} with staff and call the office.</p>
    {/if}
  </div>
</li-modal>
