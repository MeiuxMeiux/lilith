<script>
  // One guarded switch: locked (disabled, with the red checks named) while off and not
  // ready; turning off is always allowed. The owner may "Turn on anyway": a reason, then the
  // server's step-up; an overridden switch keeps showing what is still red.
  import { tick } from 'svelte';
  import { REASON_MIN, red, setSwitch, why } from '../src/api.js';

  let { api, s, checks, onchanged = () => {} } = $props();
  const reds = $derived(red(s, checks));
  const locked = $derived(!s.on && reds.length > 0);
  let asking = $state(false);
  let reason = $state('');
  let busy = $state(false);
  let result = $state({ text: '', bad: false });
  let msg = $state(null);

  async function go(on, why_ = null) {
    busy = true;
    try {
      const v = await setSwitch(api, s.key, on, why_);
      asking = false;
      reason = '';
      result = { text: `${s.label}: ${v.on ? 'on' : 'off'}${v.override ? ' (override, logged)' : ''}.`, bad: false };
      onchanged();
    } catch (e) {
      result = { text: why(e, checks), bad: true };
      onchanged(); // server wins: re-read so the switch shows its real state
    }
    busy = false;
    await tick();
    msg?.focus();
  }
</script>

<div class="card stack guard" data-switch={s.key} data-locked={locked}>
  <div class="head">
    <h3 class="grow">{s.label}</h3>
    <li-switch label={`${s.label}${locked ? ' (locked)' : ''}`} checked={s.on} disabled={locked || busy} onchange={(e) => go(e.detail?.checked === true)}></li-switch>
  </div>
  {#if locked}
    <p class="note lock" data-why>Locked until {reds.length === 1 ? 'this is' : `these ${reds.length} are`} ready: {reds.map((c) => c.label).join(', ')}.</p>
    {#if !asking}
      <li-button variant="ghost" data-act="anyway" onclick={() => (asking = true)}>Turn on anyway (owner)</li-button>
    {:else}
      <div class="stack" data-override>
        <li-input label="Reason (logged)" data-field="reason" placeholder={`At least ${REASON_MIN} characters`} value={reason} onchange={(e) => (reason = e.detail?.value ?? '')}></li-input>
        <div class="row">
          <li-button variant="danger" data-act="override" disabled={busy} onclick={() => go(true, reason)}>Turn on with passkey</li-button>
          <li-button variant="ghost" data-act="cancel" onclick={() => ((asking = false), (reason = ''))}>Cancel</li-button>
        </div>
      </div>
    {/if}
  {:else if s.on && reds.length}
    <p class="note lock" data-red-on>On by override{s.override ? ` (${s.override.by}: ${s.override.reason})` : ''}. Still not ready: {reds.map((c) => c.label).join(', ')}.</p>
  {:else if s.on}
    <p class="note" data-ready>On. Every check it needs is green.</p>
  {:else}
    <p class="note" data-ready>Ready to turn on.</p>
  {/if}
  <p class={result.bad ? 'err' : 'note'} role="status" tabindex="-1" bind:this={msg} data-result>{result.text}</p>
</div>
