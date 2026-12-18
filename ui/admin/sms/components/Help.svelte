<script>
  // MSG-04: "Who registers this number?" Closed until asked (no request on panel load);
  // opening loads the guides once, Check asks again with the sender and marks its guide.
  // The client registers (A2P 10DLC, toll-free verification, short code); we never do.
  import { tick } from 'svelte';
  import { help, verdict } from '../src/help.js';

  let { api = null } = $props();
  let open = $state(false);
  let data = $state(null);
  let sender = $state('');
  let line = $state({ text: '', bad: false });
  let out = $state(null);

  async function load(s = '') {
    try {
      data = await help(api, s);
      line = { text: s.trim() ? verdict(data) : '', bad: false };
    } catch (e) {
      line = { text: e?.message || 'The registration help did not load.', bad: true };
    }
    await tick();
    if (line.text) out?.focus();
  }

  async function toggle() {
    open = !open;
    if (open && !data) await load();
  }
</script>

<section class="stack help" data-help>
  <div class="row">
    <li-button variant="secondary" data-act="help" aria-expanded={open ? 'true' : 'false'} onclick={toggle}>{open ? 'Hide registration help' : 'Who registers this number?'}</li-button>
  </div>
  {#if open}
    {#if data}
      <p class="card who" data-who>{data.who}</p>
      <div class="row check">
        <li-input label="Sender number or Messaging Service SID" placeholder="+17275550134" data-field="sender" value={sender} oninput={(e) => (sender = e.currentTarget.value ?? '')}></li-input>
        <li-button variant="secondary" data-act="check" onclick={() => load(sender)}>Check</li-button>
      </div>
    {/if}
    <p class={line.bad ? 'err' : 'note'} tabindex="-1" role="status" aria-live="polite" bind:this={out} data-verdict>{line.text}</p>
    {#if data}
      <ul class="rows" data-guides>
        {#each data.guides as g (g.id)}
          <li class="card guide" data-guide={g.id} data-match={g.id === data.kind ? 'true' : null}>
            <h3>{g.title}</h3>
            <p class="note">{g.applies}</p>
            <ol class="acts">{#each g.steps as t, i (i)}<li>{t}</li>{/each}</ol>
          </li>
        {/each}
      </ul>
    {/if}
  {/if}
</section>
