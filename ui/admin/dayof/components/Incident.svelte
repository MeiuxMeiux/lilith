<script>
  // Incident sheet: what happened (kind), who (optional), a few words. Queued like every other
  // write, so it is never lost to a dead connection; the time is taken when it is pressed.
  import { KINDS } from '../src/api.js';
  let { kids = [], onsend, onclose } = $props();
  const at = Date.now();
  let kind = $state('');
  let who = $state('');
  let text = $state('');
  let err = $state('');
  function go() {
    if (!kind) return (err = 'Pick what happened.');
    if (text.trim().length < 3) return (err = 'Say what happened, in a few words.');
    onsend({ kind, note: text.trim().slice(0, 500), ...(who ? { dependent: who } : {}), at });
  }
</script>

<li-modal open label="Incident" data-incident onclose={onclose}>
  <div class="sheet">
    <li-segmented label="What happened" data-field="kind" value={kind} options={KINDS} onchange={(e) => ((kind = e.detail?.value ?? ''), (err = ''))}></li-segmented>
    {#if kids.length}
      <ul class="who" aria-label="Which child (optional)">
        {#each kids as k (k.id)}
          <li><li-button variant="secondary" data-who={k.id} pressed={who === k.id} onclick={() => (who = who === k.id ? '' : k.id)}>{k.name}</li-button></li>
        {/each}
      </ul>
    {/if}
    <li-input label="What happened" data-field="note" value={text} onchange={(e) => (text = e.detail?.value ?? '')}></li-input>
    {#if err}<p class="err" role="alert">{err}</p>{/if}
    <li-button variant="danger" data-act="send-incident" onclick={go}>Log incident</li-button>
  </div>
</li-modal>
