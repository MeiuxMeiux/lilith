<svelte:options customElement={{ tag: 'li-mail-boxes', shadow: 'open', extend: kit(css + bcss) }} />

<script>
  // li-mail-boxes: the mailboxes inbox. An address rail filters the threads (All, then
  // each address with its unread count); the thread list is windowed (only rows near the
  // viewport are drawn) and pages older threads as it nears the end. Opening a thread
  // shows li-mail-thread (read + reply); "New message" opens li-mail-box-compose; the
  // Addresses view manages addresses (li-mail-addresses). Test mode shows a banner.
  import { tick } from 'svelte';
  import { kit } from '../../../kit/src/host.js';
  import { addresses, threads } from '../src/boxes.js';
  import { height, nearEnd, slice } from '../src/window.js';
  import css from './mail.css?inline';
  import bcss from './boxes.css?inline';
  import './Addresses.svelte';
  import './Thread.svelte';
  import './BoxCompose.svelte';

  let { api = null, data = null } = $props();
  let view = $state('threads');
  let filter = $state(0);
  let items = $state([]);
  let next = $state(0);
  let open = $state(0);
  let composing = $state(false);
  let status = $state({ text: '', bad: false });
  let box = $state(null);
  let scroll = $state({ top: 0, view: 0, row: 0 });
  let paging = false;

  const fail = (e) => (status = { text: e.message, bad: true });
  const list = $derived(data?.items ?? []);
  const name = (a) => `${a.local}@${data?.domain || ''}`;
  const win = $derived(slice(items.length, scroll.row, scroll.top, scroll.view));
  const when = (ms) => (ms ? new Date(ms).toLocaleDateString(undefined, { month: 'short', day: 'numeric' }) : '');

  async function load() {
    try {
      const t = await threads(api, filter);
      items = t.items;
      next = t.next;
      status = { text: '', bad: false };
      await tick();
      measure();
    } catch (e) {
      fail(e);
    }
  }
  $effect(() => {
    if (api && data) load();
  });

  async function refresh() {
    try {
      data = (await addresses(api)) ?? data;
    } catch (e) {
      fail(e);
    }
  }

  function measure() {
    if (!box) return;
    const row = box.querySelector('.trow')?.offsetHeight ?? 0;
    scroll = { top: box.scrollTop, view: box.clientHeight, row: scroll.row || row };
  }

  async function onscroll() {
    measure();
    if (!next || paging || !nearEnd(box)) return;
    paging = true;
    try {
      const t = await threads(api, filter, next);
      items = [...items, ...t.items];
      next = t.next;
    } catch (e) {
      fail(e);
    } finally {
      paging = false;
    }
  }

  function pick(n) {
    filter = n;
    open = 0;
    if (box) box.scrollTop = 0;
    load();
  }
  const read = (t) => ((open = t.id), (composing = false), (t.unread = 0));
  const done = () => (load(), refresh());
</script>

<div class="stack" data-boxes>
  {#if data?.testMode}<p class="banner" data-testmode>Test mode is on: mail only goes to allowlisted addresses. Everything else is held, not sent.</p>{/if}
  <div class="row">
    <li-segmented label="Mail view" value={view} options={[{ value: 'threads', label: 'Threads' }, { value: 'addresses', label: 'Addresses' }]} onchange={(e) => (view = e.detail.value)} data-field="view"></li-segmented>
    {#if view === 'threads'}<li-button variant="secondary" data-act="new" onclick={() => ((composing = true), (open = 0))}>New message</li-button>{/if}
  </div>
  {#if view === 'addresses'}
    <li-mail-addresses {api} {data} onchanged={refresh}></li-mail-addresses>
  {:else}
    <div class="boxes split">
      <ul class="rail" aria-label="Filter by address">
        <li><li-button variant="secondary" pressed={filter === 0} data-rail="0" onclick={() => pick(0)}>All</li-button></li>
        {#each list as a (a.id)}
          <li><li-button variant="secondary" pressed={filter === a.id} data-rail={a.id} onclick={() => pick(a.id)}><span class="addr">{name(a)}</span>{#if a.unread}<span class="count" aria-label={`${a.unread} unread`}>{a.unread}</span>{/if}</li-button></li>
        {/each}
      </ul>
      <div class="stack">
        {#if items.length}
          <div class="vlist" bind:this={box} {onscroll} data-threads>
            <div use:height={win.top} aria-hidden="true"></div>
            <ul aria-label="Threads">
              {#each items.slice(win.start, win.end) as t (t.id)}
                <li><button type="button" class="trow" class:unread={t.unread} aria-current={open === t.id ? 'true' : undefined} data-thread={t.id} onclick={() => read(t)}>
                  <span class="subj">{t.subject || '(no subject)'}</span><span class="when">{when(t.at)}</span>
                  <span class="peer addr">{t.counterpart}{t.count > 1 ? ` (${t.count})` : ''}</span>{#if t.unread}<span class="count">{t.unread}</span>{/if}
                </button></li>
              {/each}
            </ul>
            <div use:height={win.bottom} aria-hidden="true"></div>
          </div>
        {:else if !status.text}
          <p class="note">No threads here yet.</p>
        {/if}
        {#if composing}<li-mail-box-compose {api} {data} from={filter} onsent={done} onclose={() => (composing = false)}></li-mail-box-compose>{/if}
        {#if open}<li-mail-thread {api} {data} thread={open} onsent={done} onclose={() => (open = 0)}></li-mail-thread>{/if}
      </div>
    </div>
  {/if}
  <p class={status.bad ? 'err' : 'note'} role="status" aria-live="polite">{status.text}</p>
</div>
