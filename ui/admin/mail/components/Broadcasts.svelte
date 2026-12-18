<svelte:options customElement={{ tag: 'li-mail-broadcasts', shadow: 'open', extend: kit(css) }} />

<script>
  // li-mail-broadcasts: write a broadcast, save it as a draft and get the server's dry
  // run (recipient count, estimated cost vs the mail:broadcast cap) BEFORE any send
  // control exists. Editing invalidates the count. Over the cap the send asks for a
  // passkey step-up (the shell client prompts on the server's StepUp answer) and the
  // server still refuses; a $0 cap explains how the owner raises it. There is no raise
  // control here for anyone: caps change only in the owner's budget screen.
  import { tick } from 'svelte';
  import { kit } from '../../../kit/src/host.js';
  import { draft, dryRun, send } from '../src/api.js';
  import { dollars, sendError } from '../src/money.js';
  import css from './mail.css?inline';

  const RAISE = 'Only the owner can raise the mail budget cap, after confirming with a passkey, in the budget settings.';
  let { api = null } = $props();
  let list = $state('newsletter');
  let subject = $state('');
  let text = $state('');
  let id = $state(0);
  let plan = $state(null);
  let busy = $state(false);
  let status = $state({ text: '', bad: false });
  let summary = $state(null);
  const raise = $derived(plan?.raise || RAISE);

  function edit(set) {
    return (e) => {
      set(e.currentTarget.value ?? '');
      plan = null;
      id = 0;
    };
  }

  async function count() {
    if (!list.trim() || !subject.trim() || !text.trim()) return (status = { text: 'Fill in the list, subject and message first.', bad: true });
    busy = true;
    try {
      id = id || (await draft(api, { list, subject, text }));
      plan = await dryRun(api, id);
      status = { text: '', bad: false };
      await tick();
      summary?.focus();
    } catch (e) {
      status = { text: e.message, bad: true };
    }
    busy = false;
  }

  async function go() {
    busy = true;
    try {
      const n = await send(api, id);
      status = { text: `Queued ${n} mail${n === 1 ? '' : 's'}.`, bad: false };
      plan = null;
      id = 0;
    } catch (e) {
      status = { text: sendError(e, plan), bad: true };
    }
    busy = false;
  }
</script>

<div class="stack" data-broadcasts>
  <h3 class="h3">Broadcasts</h3>
  <li-input label="List" data-field="list" hint="The list slug, like newsletter." value={list} oninput={edit((v) => (list = v))}></li-input>
  <li-input label="Subject" data-field="subject" value={subject} oninput={edit((v) => (subject = v))}></li-input>
  <label class="label" for="b-text">Message (plain text)</label>
  <textarea id="b-text" class="paste" rows="8" data-field="text" value={text} oninput={edit((v) => (text = v))}></textarea>
  <div class="row">
    <li-button variant="secondary" data-act="dry-run" disabled={busy} onclick={count}>Save draft and count recipients</li-button>
  </div>
  {#if plan}
    <article class="card stack" aria-labelledby="plan-h" data-plan>
      <h4 id="plan-h" class="h4" tabindex="-1" bind:this={summary}>Dry run: <span data-count>{plan.count}</span> recipient{plan.count === 1 ? '' : 's'}</h4>
      <p class="note">Confirmed subscribers only; unsubscribed and suppressed addresses are left out.</p>
      <dl class="facts">
        <dt>Estimated cost</dt><dd data-estimate>{dollars(plan.estimate)}</dd>
        <dt>Spent this month</dt><dd data-spent>{dollars(plan.spent)}</dd>
        <dt>Monthly cap</dt><dd data-cap>{dollars(plan.cap)}</dd>
      </dl>
      {#if plan.cap === 0}
        <p class="warn" data-cap-zero>The mail budget cap is $0, so no broadcast can be sent yet. {raise}</p>
      {:else if plan.over}
        <p class="warn" data-over>This send would pass the cap. Sending asks for a passkey confirmation, and the server still refuses until the cap is raised. {raise}</p>
      {/if}
      <div class="row">
        <li-button data-act="send" disabled={busy} variant={plan.over ? 'secondary' : 'primary'} onclick={go}>
          {plan.over ? 'Confirm with passkey and send' : `Send to ${plan.count}`}
        </li-button>
      </div>
    </article>
  {/if}
  <p class={status.bad ? 'err' : 'note'} role="status" aria-live="polite">{status.text}</p>
</div>
