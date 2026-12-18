<script>
  // L1-06 credential status card: which key mode is set, what is still missing (plain
  // words), the sender, the key as fingerprint + last four only, and why sends are refused
  // (the $0 cap). Read only: the mode is shown, not changed here; keys are set in Keys.
  import { creds, blocker, MODES } from '../src/creds.js';

  let { api = null } = $props();
  let c = $state(null);
  let err = $state('');

  $effect(() => {
    if (!api) return;
    creds(api).then(
      (v) => ((c = v), (err = '')),
      (e) => (err = e?.message || 'The SMS key status did not load.'),
    );
  });
</script>

<section class="stack card" aria-labelledby="sms-creds-h" data-creds>
  <h3 id="sms-creds-h">Keys for texting</h3>
  {#if c}
    <li-segmented label="Key mode" data-field="mode" value={c.mode} options={MODES} disabled></li-segmented>
    <p class={c.ready && c.cap > 0 ? 'note' : 'err'} role="status" data-blocker>{blocker(c)}</p>
    {#if c.missing.length}
      <ul class="acts" data-missing>{#each c.missing as m, i (i)}<li>{m}</li>{/each}</ul>
    {/if}
    <dl class="facts">
      <dt>Sender</dt><dd data-sender>{c.sender || 'not set'}</dd>
      <dt>Key</dt><dd data-key>{c.key ? `${c.key.fingerprint} (ends ${c.key.last4 || '----'})` : 'not set'}</dd>
    </dl>
    <a class="keys" href="#/p/keys" data-act="keys">Set or replace the key in Keys</a>
  {/if}
  <p class="err" role="alert" data-creds-err>{err}</p>
</section>
