<svelte:options customElement={{ tag: 'li-mail-deliver', shadow: 'open', extend: kit(css) }} />

<script>
  // li-mail-deliver: the deliverability checklist (SPF, DKIM, Return-Path, DMARC) as
  // human instructions with copy buttons for each host and value. Nothing here looks up,
  // checks or changes DNS: the person makes the change at their DNS host.
  import { kit } from '../../../kit/src/host.js';
  import { deliverability } from '../src/api.js';
  import css from './mail.css?inline';

  let { api = null } = $props();
  let doc = $state(null);
  let status = $state({ text: 'Loading the checklist.', bad: false });

  $effect(() => {
    if (!api) return;
    deliverability(api).then(
      (d) => ((doc = d), (status = { text: '', bad: false })),
      (e) => (status = { text: e.message, bad: true }),
    );
  });

  async function copy(what, v) {
    try {
      await navigator.clipboard.writeText(v);
      status = { text: `Copied the ${what}.`, bad: false };
    } catch {
      status = { text: `Copy failed: select the ${what} and copy it by hand.`, bad: true };
    }
  }
</script>

<div class="stack" data-deliver>
  <h3 class="h3">Deliverability{#if doc}{': '}{doc.domain}{/if}</h3>
  {#if doc}
    <p class="note" data-note>{doc.note}</p>
    <ol class="rows">
      {#each doc.checks as c (c.id)}
        <li class="card stack" data-check={c.id}>
          <h4 class="h4">{c.title} <span class="note">({c.type} record, {c.state === 'verified' ? 'verified' : 'not checked by Lilith'})</span></h4>
          <p>{c.how}</p>
          <div class="kv">
            <span class="label">Host</span><code class="code" data-host>{c.host}</code>
            <li-button variant="secondary" data-act="copy-host" aria-label="Copy {c.title} host" onclick={() => copy(`${c.title} host`, c.host)}>Copy</li-button>
            <span class="label">Value</span><code class="code" data-value>{c.value}</code>
            <li-button variant="secondary" data-act="copy-value" aria-label="Copy {c.title} value" onclick={() => copy(`${c.title} value`, c.value)}>Copy</li-button>
          </div>
        </li>
      {/each}
    </ol>
  {/if}
  <p class={status.bad ? 'err' : 'note'} role="status" aria-live="polite">{status.text}</p>
</div>
