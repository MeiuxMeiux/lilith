<svelte:options customElement={{ tag: 'li-mail-thread', shadow: 'open', props: { thread: { type: 'Number' } }, extend: kit(css + bcss) }} />

<script>
  // li-mail-thread: one conversation, oldest first. HTML mail renders in a sandboxed
  // srcdoc frame (sandbox="": no scripts, forms or same-origin) with its own CSP; remote
  // images stay off until "Show remote images" for that message. Plain text shows as text.
  // Sent messages carry their state; a held one says why. The reply box sends from the
  // thread's address (signature added by the server) and fires `sent`.
  import { tick } from 'svelte';
  import { emit, kit } from '../../../kit/src/host.js';
  import { reply, sentNote, thread as load } from '../src/boxes.js';
  import { hasRemote, size, srcdoc } from '../src/frame.js';
  import { idem } from '../src/money.js';
  import css from './mail.css?inline';
  import bcss from './boxes.css?inline';

  let { api = null, data = null, thread = 0 } = $props();
  const me = $host();
  let t = $state(null);
  let remote = $state({});
  let text = $state('');
  let key = idem();
  let head = $state(null);
  let status = $state({ text: '', bad: false });
  const fail = (e) => (status = { text: e.message, bad: true });
  const from = $derived(data?.items?.find((a) => a.id === t?.address));
  const when = (ms) => (ms ? new Date(ms).toLocaleString(undefined, { dateStyle: 'medium', timeStyle: 'short' }) : '');

  async function get(focus) {
    try {
      t = await load(api, thread);
      if (!focus) return;
      await tick();
      head?.focus();
    } catch (e) {
      fail(e);
    }
  }
  $effect(() => {
    if (!api || !thread) return;
    remote = {};
    status = { text: '', bad: false };
    get(true);
  });

  async function send() {
    if (!text.trim()) return (status = { text: 'Write a reply first.', bad: true });
    try {
      const r = await reply(api, thread, key, text);
      status = { text: sentNote(r), bad: r.status === 'held' };
      text = '';
      key = idem();
      await get(false);
      emit(me, 'sent', { id: r.id, status: r.status });
    } catch (e) {
      fail(e);
    }
  }
</script>

{#if t}
  <article class="card stack" aria-labelledby="th-h" data-thread-view={t.id}>
    <div class="row">
      <h4 id="th-h" class="h4" tabindex="-1" bind:this={head}>{t.subject || '(no subject)'}</h4>
      <li-button variant="secondary" data-act="close-thread" onclick={() => emit(me, 'close', {})}>Close</li-button>
    </div>
    {#each t.messages as m (m.id)}
      <section class="msg" class:out={m.out} data-message={m.id} aria-label={`${m.out ? 'Sent' : 'Received'} ${when(m.at)}`}>
        <p class="note">
          {m.out ? 'Sent from' : 'From'} <span class="addr">{m.from}</span> to <span class="addr">{m.to}</span>, {when(m.at)}
          {#if m.out && m.status}<span class="chip" class:held={m.status === 'held'} data-state={m.status}>{m.status === 'held' ? 'Held' : m.status}</span>{/if}
        </p>
        {#if m.out && m.status === 'held'}<p class="err" data-held>Held, not sent{m.reason ? `: ${m.reason}` : ''}.</p>{/if}
        {#if m.html}
          <div class="frame-wrap">
            <iframe class="frame" title={`Message from ${m.from}`} sandbox="" referrerpolicy="no-referrer" srcdoc={srcdoc(m.html, !!remote[m.id])} data-frame></iframe>
          </div>
          {#if hasRemote(m.html) && !remote[m.id]}
            <div class="row">
              <span class="note">Remote images are off (they can tell the sender you opened this).</span>
              <li-button variant="secondary" data-act="remote" onclick={() => (remote = { ...remote, [m.id]: true })}>Show remote images</li-button>
            </div>
          {/if}
        {:else}
          <pre class="body">{m.text}</pre>
        {/if}
        {#if m.attachments.length}
          <ul class="atts" aria-label="Attachments">
            {#each m.attachments as a (a.id)}
              <li class="chip" class:held={!!a.refused} data-att={a.id}>{a.name} ({size(a.size)}{a.refused ? `, refused: ${a.refused}` : ''})</li>
            {/each}
          </ul>
        {/if}
      </section>
    {/each}
    <div class="stack" data-reply>
      <label class="label" for="r-text">Reply from <span class="addr">{from ? `${from.local}@${data?.domain || ''}` : 'this address'}</span></label>
      <textarea id="r-text" class="paste" rows="6" data-field="reply" bind:value={text}></textarea>
      <div class="row"><li-button data-act="reply" onclick={send}>Send reply</li-button></div>
    </div>
    <p class={status.bad ? 'err' : 'note'} role="status" aria-live="polite" data-reply-status>{status.text}</p>
  </article>
{:else}
  <p class={status.bad ? 'err' : 'note'} role="status" aria-live="polite">{status.text || 'Loading the thread.'}</p>
{/if}
