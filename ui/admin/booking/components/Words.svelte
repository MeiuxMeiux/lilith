<script>
  // Mail words (DS-111): the words each action's mail starts from (Accept, Hold, Decline,
  // Cancel), one card each with Subject + Message and "Use the plain words" to reset it.
  // Fill-ins are listed once; Save writes `mail_words` into the intake settings next to
  // everything else (never touching availability). The action sheet starts from these.
  import { untrack } from 'svelte';
  import { saveSettings } from '../src/api.js';
  import { ACTIONS, DEFAULTS, FILLINS, flat, model } from '../src/fill.js';
  import { ACTION, why } from '../src/words.js';

  let { api = null, saved = {}, onsaved } = $props();
  let m = $state(untrack(() => model(saved?.mail_words)));
  let busy = $state(false);
  let err = $state('');
  let done = $state('');
  const TITLE = { ...ACTION, cancel: 'Cancel' };

  const reset = (a) => ((m[a] = { ...DEFAULTS[a] }), (done = ''));
  async function save() {
    [busy, err, done] = [true, '', ''];
    try {
      const next = { ...saved, mail_words: flat(m) };
      await saveSettings(api, next);
      done = 'Mail words saved. The next action starts from them.';
      onsaved?.(next);
    } catch (e) {
      err = e?.status === 403 ? 'Your role cannot change the mail words (needs intake.manage).' : why(e, true);
    } finally {
      busy = false;
    }
  }
</script>

<div class="stack" data-words>
  <p class="note" data-fillins>Words in braces are filled in for each request: {FILLINS.map((f) => `{${f}}`).join(' ')}</p>
  {#each ACTIONS as a (a)}
    <div class="card stack tight" data-word={a}>
      <span class="name">{TITLE[a]}</span>
      <li-input label="Subject" data-field="subject" value={m[a].subject} oninput={(e) => (m[a].subject = e.currentTarget.value ?? '')}></li-input>
      <label class="note" for={`words-${a}`}>Message</label>
      <textarea id={`words-${a}`} class="paste" rows="6" data-field="text" bind:value={m[a].text}></textarea>
      <div class="row"><li-button variant="secondary" data-act="reset" onclick={() => reset(a)}>Use the plain words</li-button></div>
    </div>
  {/each}
  <p class="err" role="alert" data-err>{err}</p>
  <p class="note" role="status" data-done>{done}</p>
  <div class="row"><li-button data-act="save-words" disabled={busy} onclick={save}>Save mail words</li-button></div>
</div>
