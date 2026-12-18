<svelte:options customElement={{ tag: 'li-mail-compose', shadow: 'open', extend: kit(css) }} />

<script>
  // li-mail-compose: one transactional mail. Pick a template (li-select) and fill its
  // variables, or write plain text. "Preview" asks the server to render the template
  // (shown as text, never HTML); "Send" queues it once per draft (idempotency key).
  // Tab order follows the reading order: recipient, template, fields, preview, send.
  import { kit } from '../../../kit/src/host.js';
  import { compose, preview, templates } from '../src/api.js';
  import { idem } from '../src/money.js';
  import css from './mail.css?inline';

  let { api = null } = $props();
  let list = $state([]);
  let to = $state('');
  let pick = $state('');
  let vars = $state({});
  let subject = $state('');
  let text = $state('');
  let shown = $state(null);
  let key = idem();
  let status = $state({ text: '', bad: false });
  const tpl = $derived(list.find((t) => t.name === pick) ?? null);
  const val = (e) => e.currentTarget.value ?? '';
  const fail = (e) => (status = { text: e.message, bad: true });

  $effect(() => {
    if (api) templates(api).then((t) => (list = t), fail);
  });

  function choose(e) {
    pick = e.detail?.value ?? '';
    vars = {};
    shown = null;
  }

  async function show() {
    try {
      shown = await preview(api, pick, $state.snapshot(vars));
      status = { text: '', bad: false };
    } catch (e) {
      fail(e);
    }
  }

  async function go() {
    if (!to.trim()) return (status = { text: 'Enter a recipient address first.', bad: true });
    const body = tpl ? { idem_key: key, to, template: pick, vars: $state.snapshot(vars) } : { idem_key: key, to, subject, text };
    try {
      const r = await compose(api, body);
      status = r.status === 'held' ? { text: `Held, not sent: ${r.reason || 'suppressed address'}.`, bad: true } : { text: `Queued as mail #${r.id}.`, bad: false };
      key = idem();
    } catch (e) {
      fail(e);
    }
  }
</script>

<div class="stack" data-compose>
  <h3 class="h3">Compose</h3>
  <li-input label="To" type="email" data-field="to" value={to} oninput={(e) => (to = val(e))}></li-input>
  <li-select label="Template" value={pick} data-field="template" onchange={choose}>
    <li-option value="">Plain text (no template)</li-option>
    {#each list as t (t.name)}<li-option value={t.name}>{t.title}</li-option>{/each}
  </li-select>
  {#if tpl}
    <fieldset class="vars stack">
      <legend class="label">Template variables</legend>
      {#each tpl.vars as v (v)}
        <li-input label={v} data-var={v} value={vars[v] ?? ''} oninput={(e) => (vars[v] = val(e))}></li-input>
      {:else}
        <p class="note">This template has no variables.</p>
      {/each}
    </fieldset>
  {:else}
    <li-input label="Subject" data-field="subject" value={subject} oninput={(e) => (subject = val(e))}></li-input>
    <label class="label" for="c-text">Message (plain text)</label>
    <textarea id="c-text" class="paste" rows="8" data-field="text" bind:value={text}></textarea>
  {/if}
  <div class="row">
    {#if tpl}<li-button variant="secondary" data-act="preview" onclick={show}>Preview</li-button>{/if}
    <li-button data-act="send" onclick={go}>Send</li-button>
  </div>
  {#if shown}
    <article class="card stack" aria-label="Preview" data-preview>
      <p class="label">{shown.subject}</p>
      <pre class="body">{shown.text}</pre>
    </article>
  {/if}
  <p class={status.bad ? 'err' : 'note'} role="status" aria-live="polite">{status.text}</p>
</div>
