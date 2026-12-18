<script>
  // One ticket. Body, page address and user agent are plain text nodes (never HTML, the
  // address is not a live link: Copy puts it on the clipboard). Screenshots are same-origin
  // img thumbnails from the shots route; one opens full size inline (no li-modal: it
  // inerts body siblings and cannot see into the shell's shadow). With tickets.triage:
  // status moves allowed from here (a 409 refetches the ticket and the list), Hide with an
  // inline confirm (status wontfix + hidden, never deleted) and the comment form (Thread).
  import { tick } from 'svelte';
  import { hide, open, setStatus, shotUrl, MOVES } from '../src/api.js';
  import { KIND, STATUS, when, why } from '../src/words.js';
  import Thread from './Thread.svelte';
  import Anchor from './Anchor.svelte';
  import Idea from './Idea.svelte';

  let { api, t, triage = false, fresh, onstale } = $props();
  let busy = $state(false);
  let msg = $state({ text: '', bad: false });
  let big = $state(''); // the screenshot shown full size
  let asking = $state(false);
  let box = $state();

  /** Run a write, then show `ok`; a 409 refetches (onstale) and says why. */
  async function write(fn, ok) {
    busy = true;
    msg = { text: '', bad: false };
    try {
      await fn();
      msg = { text: ok, bad: false };
    } catch (e) {
      msg = { text: why(e), bad: true };
      if (e?.status === 409) await onstale();
    } finally {
      busy = false;
    }
  }
  const move = (to) => write(async () => (await setStatus(api, t.id, to), fresh(await reload())), `Status: ${STATUS[to]}.`);
  const reload = () => open(api, t.id);
  async function ask(on) {
    asking = on;
    await tick();
    box?.querySelector(`li-button[data-act="${on ? 'confirm' : 'hide'}"]`)?.focus();
  }
  const doHide = () => write(async () => (await hide(api, t.id), (asking = false), fresh(await reload())), 'Hidden. The ticket is kept as won’t fix.');
  async function copy() {
    try {
      await navigator.clipboard.writeText(t.page_url);
      msg = { text: 'Page address copied.', bad: false };
    } catch {
      msg = { text: 'Copy is not available here; select the address instead.', bad: true };
    }
  }
</script>

<article class="stack" aria-labelledby="t-h" data-detail={t.id} bind:this={box}>
  <h3 id="t-h" class="name">#{t.number} {t.title}</h3>
  <p class="row">
    <span class="chip" data-kind={t.kind}>{KIND[t.kind]}</span>
    <span class="chip" data-chip={t.status}>{STATUS[t.status]}</span>
    {#if t.hidden}<span class="chip" data-hidden>Hidden</span>{/if}
    <span class="note">{when(t.created)}{t.reporter ? `, from ${t.reporter}` : ''}</span>
  </p>
  <p class="body" data-body>{t.body}</p>
  <dl class="fields">
    <dt>Page</dt>
    <dd class="row"><span class="code" data-url>{t.page_url || 'not given'}</span>
      {#if t.page_url}<li-button variant="secondary" data-act="copy" onclick={copy}>Copy</li-button>{/if}</dd>
    <dt>Browser</dt>
    <dd class="code" data-ua>{t.user_agent || 'not given'}</dd>
  </dl>
  <Anchor {t} />
  <Idea {api} {t} {triage} {fresh} />
  {#if t.shots.length}
    <section class="stack" aria-label="Screenshots" data-shots>
      <div class="row">
        {#each t.shots as s, i (s.id)}
          <li-button variant="secondary" data-act="shot" data-shot={s.id} pressed={big === s.id} onclick={() => (big = big === s.id ? '' : s.id)}>
            <img class="thumb" src={shotUrl(t.id, s.id)} alt={`Screenshot ${i + 1}, ${s.w} by ${s.h}`} width={s.w || null} height={s.h || null} loading="lazy" />
          </li-button>
        {/each}
      </div>
      {#if big}
        <figure class="stack full" data-full={big}>
          <img src={shotUrl(t.id, big)} alt="Screenshot, full size" />
          <li-button variant="secondary" data-act="close-shot" onclick={() => (big = '')}>Close screenshot</li-button>
        </figure>
      {/if}
    </section>
  {/if}
  {#if triage}
    <div class="row" role="group" aria-label="Move ticket" data-moves>
      {#each MOVES[t.status] ?? [] as to (to)}
        <li-button variant="secondary" data-act={`to-${to}`} disabled={busy} onclick={() => move(to)}>{STATUS[to]}</li-button>
      {/each}
      {#if !t.hidden && !asking}<li-button class="end" variant="danger" data-act="hide" disabled={busy} onclick={() => ask(true)}>Hide</li-button>{/if}
    </div>
    {#if asking}
      <!-- svelte-ignore a11y_no_noninteractive_element_interactions (Esc cancels the inline confirm) -->
      <div class="confirm stack" role="group" aria-label="Hide confirmation" data-confirm onkeydown={(e) => e.key === 'Escape' && ask(false)}>
        <p>Hide this ticket? It becomes won’t fix and leaves the public view; nothing is deleted.</p>
        <div class="row">
          <li-button variant="danger" data-act="confirm" disabled={busy} onclick={doHide}>Hide</li-button>
          <li-button variant="secondary" data-act="cancel" onclick={() => ask(false)}>Cancel</li-button>
        </div>
      </div>
    {/if}
  {/if}
  <p class={msg.bad ? 'err' : 'note'} role="status" aria-live="polite" data-result>{msg.text}</p>
  <Thread {api} {t} {triage} {fresh} />
</article>
