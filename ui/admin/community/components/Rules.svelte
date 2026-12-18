<script>
  // Hold rules (admins only; the parent mounts this only when community.rules is held):
  // new-account hold window in days, hold posts with links, mention cap. Save PUTs all three.
  import { untrack } from 'svelte';
  import { saveRules } from '../src/api.js';

  let { api, run, value } = $props();
  const v0 = untrack(() => value); // the form owns its fields after the first load
  let days = $state(String(v0.new_days));
  let links = $state(v0.links);
  let mentions = $state(String(v0.max_mentions));
  let error = $state('');
  let saved = $state('');
  let busy = $state(false);
  const num = (v, max) => (/^\d{1,3}$/.test(v.trim()) && Number(v) <= max ? Number(v.trim()) : -1);

  async function submit() {
    saved = '';
    const r = { new_days: num(days, 365), links, max_mentions: num(mentions, 20) };
    if (r.new_days < 0 || r.max_mentions < 0) return void (error = 'Days: 0 to 365 (0 = off). Mentions: 0 to 20.');
    busy = true;
    error = (await run(() => saveRules(api, r))) ?? '';
    busy = false;
    if (!error) saved = 'Hold rules saved.';
  }
</script>

<div class="card stack" data-part="rules">
  <h3>Hold rules</h3>
  <p class="note">Posts matching a rule wait in the queue until a moderator approves them. Moderators are exempt.</p>
  <li-input label="Hold posts from accounts newer than (days)" data-field="new_days" type="number" value={days} error={error}
    oninput={(e) => ((days = e.currentTarget.value ?? ''), (error = ''))}></li-input>
  <li-switch label="Hold posts that contain links" data-field="links" checked={links}
    onchange={(e) => (links = e.detail.checked)}></li-switch>
  <li-input label="Hold posts with more mentions than" data-field="max_mentions" type="number" value={mentions}
    oninput={(e) => ((mentions = e.currentTarget.value ?? ''), (error = ''))}></li-input>
  <div class="row"><li-button data-act="save-rules" variant="primary" disabled={busy} onclick={submit}>Save rules</li-button></div>
  <p class="note" role="status" data-saved>{saved}</p>
</div>
