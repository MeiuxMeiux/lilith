<svelte:options customElement={{ tag: 'li-sms-setup', shadow: 'open', extend: kit(css) }} />

<script>
  // li-sms-setup: the SMS setup wizard. Lists the plan's steps with a state chip and the
  // ledger cost of each, plus the total. "Approve plan" sends the plan hash (a stale hash
  // reloads the plan); "Run setup" applies the remaining steps on the fake provider only
  // (a live or missing provider is keeper-only). Both need a fresh passkey: a 403 step_up
  // opens the shell's li-step-up prompt and retries once. A cap refusal shows the cap and
  // the cost due; there is no raise control here for anyone. Every result message takes
  // focus. Resource ids are shown only in the masked form the API returns.
  import { tick } from 'svelte';
  import { kit } from '../../../kit/src/host.js';
  import { approve, run, status } from '../src/api.js';
  import { cost, dollars, why } from '../src/words.js';
  import css from './sms.css?inline';
  import Creds from './Creds.svelte';
  import Help from './Help.svelte';

  const askStepUp = async () => (await document.querySelector('li-step-up')?.ask?.()) === true;
  let { api = null, stepUp = askStepUp } = $props();
  let plan = $state(null);
  let busy = $state(false);
  let result = $state({ text: '', bad: false, cap: null });
  let msg = $state(null);
  const todo = $derived(plan ? plan.steps.filter((s) => s.state !== 'applied').length : 0);

  async function load() {
    plan = await status(api);
  }

  async function say(text, bad = false, cap = null) {
    result = { text, bad, cap };
    await tick();
    msg?.focus();
  }

  async function act(go, ok) {
    busy = true;
    try {
      const text = ok(await go());
      await load();
      await say(text);
    } catch (e) {
      const w = why(e);
      if (w.stale || w.reload) await load().catch(() => {});
      await say(w.text, true, w.cap ?? null);
    }
    busy = false;
  }

  const onApprove = () => act(() => approve(api, plan.hash, stepUp), () => 'Plan approved. Run setup when ready.');
  const onRun = () =>
    act(
      () => run(api, stepUp),
      (ran) => (ran.length ? `Setup complete: ${ran.length} step${ran.length === 1 ? '' : 's'} ran.` : 'Setup was already complete.'),
    );

  $effect(() => {
    if (api) load().catch((e) => say(e.message, true));
  });
</script>

<section class="stack" aria-labelledby="sms-h" data-sms>
  <h2 id="sms-h">SMS setup</h2>
  <p class="note">Each step creates or adopts one provider resource, in order. Running here uses the fake provider only.</p>
  <Creds {api} />
  {#if plan}
    <ol class="rows" data-steps>
      {#each plan.steps as s (s.step)}
        <li class="card item" data-step={s.step}>
          <span class="name">{s.step}</span>
          <span class="chip" data-state={s.state}>{s.state}</span>
          <span class="code" data-cost>{cost(s)}</span>
          {#if s.resource}<span class="code" data-resource>{s.resource}</span>{/if}
          {#if s.actions.length}
            <ul class="acts">{#each s.actions as a, i (i)}<li>{a}</li>{/each}</ul>
          {/if}
        </li>
      {/each}
    </ol>
    <dl class="facts">
      <dt>Total once</dt><dd data-total-once>{dollars(plan.total.once)}</dd>
      <dt>Total monthly</dt><dd data-total-month>{dollars(plan.total.month)}</dd>
      <dt>Plan</dt><dd data-approved>{plan.approved ? 'approved' : 'not approved'}</dd>
    </dl>
    <div class="row">
      <li-button variant={plan.approved ? 'secondary' : 'primary'} data-act="approve" disabled={busy || todo === 0} onclick={onApprove}>Approve plan</li-button>
      <li-button variant={plan.approved ? 'primary' : 'secondary'} data-act="run" disabled={busy} onclick={onRun}>Run setup</li-button>
    </div>
  {/if}
  <p class={result.bad ? 'err' : 'note'} tabindex="-1" role="status" aria-live="polite" bind:this={msg} data-result>{result.text}</p>
  {#if result.cap !== null}
    <dl class="facts warn" data-cap>
      <dt>Spending cap</dt><dd>sms:setup</dd>
      <dt>Due now</dt><dd data-due>{dollars(result.cap)}</dd>
      <dt>To change it</dt><dd>Only the owner changes caps, in the budget settings.</dd>
    </dl>
  {/if}
  <Help {api} />
</section>
