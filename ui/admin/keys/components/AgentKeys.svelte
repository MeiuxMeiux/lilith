<svelte:options customElement={{ tag: 'li-agent-keys', shadow: 'open', extend: kit(css) }} />

<script>
  // li-agent-keys: keys an AI agent (for example Claude Code over MCP) uses to work on
  // the site. Hidden unless the caller may manage agent keys (GET 403). New key: a name,
  // permission ticks (read + edit by default, never publish), a lifetime; the key is
  // shown once with Copy and dropped on Done. Revoke asks once more. The shell client
  // brings the passkey prompt when the server wants a fresh step-up.
  import { kit } from '../../../kit/src/host.js';
  import { DAYS, DEFAULT, SCOPES, listKeys, mintKey, problem, reason, revokeKey, status } from '../src/agents.js';
  import css from './keys.css?inline';

  let { api = null } = $props();
  let keys = $state(null);
  let open = $state(false);
  let busy = $state(false);
  let label = $state('');
  let picked = $state([...DEFAULT]);
  let days = $state('90');
  let token = $state('');
  let copied = $state('');
  let asking = $state('');
  let msg = $state({ text: '', bad: false });
  const say = (text, bad = false) => (msg = { text, bad });
  const day = (ms) => new Date(ms).toLocaleDateString();

  async function load() {
    try {
      keys = await listKeys(api);
    } catch (e) {
      say(reason(e), true);
    }
  }
  $effect(() => {
    if (api?.get) load();
  });

  function tick(name, on) {
    picked = on ? [...new Set([...picked, name])] : picked.filter((n) => n !== name);
  }
  async function make() {
    const bad = problem(label, picked);
    if (bad) return say(bad, true);
    busy = true;
    say('Confirm with your passkey if asked.');
    try {
      token = (await mintKey(api, label.trim(), picked, Number(days))).token;
      (open = false), (label = ''), (picked = [...DEFAULT]), (copied = '');
      say('');
      await load();
    } catch (e) {
      say(reason(e), true);
    } finally {
      busy = false;
    }
  }
  async function copy() {
    try {
      await navigator.clipboard.writeText(token);
      copied = 'Copied.';
    } catch {
      copied = 'Copy failed. Select the key and copy it by hand.';
    }
  }
  async function revoke(id) {
    busy = true;
    try {
      await revokeKey(api, id);
      (asking = ''), say('Revoked. It stops working on its next call.');
      await load();
    } catch (e) {
      say(reason(e), true);
    } finally {
      busy = false;
    }
  }
</script>

{#if keys}
  <section class="card stack" aria-labelledby="ah" data-agents>
    <h3 id="ah">Agent keys</h3>
    <p class="note">An agent key lets an AI assistant work on the site through its MCP door, only with the permissions you tick. Every call is in the audit log.</p>
    {#if token}
      <div class="stack" role="group" aria-label="New agent key, shown once" data-agent-token>
        <p>Copy this key now. It is never shown again.</p>
        <code class="tok">{token}</code>
        <div class="row">
          <li-button data-act="agent-copy" variant="primary" onclick={copy}>Copy key</li-button>
          <li-button data-act="agent-done" variant="secondary" onclick={() => ((token = ''), (copied = ''))}>Done</li-button>
        </div>
        <p class="note" aria-live="polite">{copied}</p>
      </div>
    {:else if open}
      <div class="stack" role="group" aria-label="New agent key" data-agent-new>
        <li-input label="Name" hint="For example the computer it lives on." value={label} oninput={(e) => (label = e.currentTarget.value ?? '')} data-field="label"></li-input>
        {#each SCOPES as [name, words] (name)}
          <li-check label={words} value={name} checked={picked.includes(name)} data-scope={name} onchange={(e) => tick(name, e.detail?.checked === true)}></li-check>
        {/each}
        <li-select label="Lasts" value={days} data-field="days" onchange={(e) => (days = e.detail?.value ?? days)}>
          {#each DAYS as d (d)}<li-option value={String(d)}>{d} days</li-option>{/each}
        </li-select>
        <div class="row">
          <li-button data-act="agent-make" variant="primary" disabled={busy} onclick={make}>Make key</li-button>
          <li-button data-act="agent-cancel" variant="ghost" disabled={busy} onclick={() => ((open = false), say(''))}>Cancel</li-button>
        </div>
      </div>
    {:else}
      <div class="row"><li-button data-act="agent-new" variant="secondary" onclick={() => ((open = true), say(''))}>New agent key</li-button></div>
    {/if}
    {#each keys as k (k.id)}
      <div class="row" data-agent={k.id}>
        <span><strong>{k.label}</strong> · {k.scopes.join(', ')} · {status(k)} · until {day(k.expires_ms)}</span>
        {#if status(k) === 'Active'}
          {#if asking === k.id}
            <li-button data-act="agent-revoke-yes" variant="danger" disabled={busy} onclick={() => revoke(k.id)}>Confirm revoke</li-button>
            <li-button data-act="agent-revoke-no" variant="ghost" onclick={() => (asking = '')}>Cancel</li-button>
          {:else}
            <li-button data-act="agent-revoke" variant="ghost" onclick={() => (asking = k.id)}>Revoke</li-button>
          {/if}
        {/if}
      </div>
    {:else}
      <p class="note">No agent keys yet.</p>
    {/each}
    <p class={msg.bad ? 'warn' : 'note'} role="status" aria-live="polite">{msg.text}</p>
  </section>
{/if}
