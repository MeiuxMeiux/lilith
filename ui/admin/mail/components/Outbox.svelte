<svelte:options customElement={{ tag: 'li-mail-outbox', shadow: 'open', extend: kit(css) }} />

<script>
  // li-mail-outbox: sent and waiting mail, newest first, in its own tab. Filter by status,
  // search subject or address, a plain reason on every row that did not leave, Export CSV
  // of the rows on screen (addresses stay masked as returned). A full page (50) says the
  // list is partial.
  import { kit } from '../../../kit/src/host.js';
  import { outbox } from '../src/api.js';
  import { PAGE, STATES, csvHref, reason, shown, word } from '../src/outbox.js';
  import css from './mail.css?inline';

  let { api = null } = $props();
  let all = $state([]);
  let state = $state('all');
  let q = $state('');
  let err = $state('');
  let ready = $state(false);
  const rows = $derived(shown(all, state, q));

  $effect(() => {
    if (!api) return;
    outbox(api)
      .then((o) => ((all = o), (ready = true)))
      .catch((e) => (err = e?.status === 403 ? 'No access. Your role cannot see sent mail.' : e.message));
  });
</script>

<div class="stack" data-outbox>
  <h3 class="h3">Outbox</h3>
  <p class="err" role="alert" data-out-err>{err}</p>
  {#if ready}
    <div class="row">
      <li-input class="grow" type="search" label="Search subject or address" data-field="search" value={q} oninput={(e) => (q = e.currentTarget.value ?? '')}></li-input>
      <li-segmented label="Show" data-state value={state} options={STATES} onchange={(e) => (state = e.detail.value)}></li-segmented>
    </div>
    {#if all.length >= PAGE}<p class="note" data-partial>Showing the latest {PAGE} mails only; older ones are not listed here.</p>{/if}
    {#if rows.length}
      <ul class="rows" aria-label="Sent and waiting mail">
        {#each rows as m (m.id)}
          <li class="card stack tight" data-out={m.id}>
            <span class="name">{m.subject || '(no subject)'}</span>
            <span class="note">to <span class="addr">{m.to}</span> · {m.stream} · <span data-state>{word(m.status)}</span></span>
            {#if m.status !== 'sent'}<span class="note" data-why>{reason(m)}</span>{/if}
          </li>
        {/each}
      </ul>
      <a class="dl" data-csv href={csvHref(rows)} download="outbox.csv">Export CSV</a>
    {:else}
      <p class="note" data-out-empty>{all.length ? 'No mail matches. Clear the search or pick All.' : 'Nothing sent yet.'}</p>
    {/if}
  {/if}
</div>
