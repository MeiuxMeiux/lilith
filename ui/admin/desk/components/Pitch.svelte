<script>
  // Pitch form: kind (li-select) + headline (1..300 characters). POST /p/desk/stories with
  // CSRF; a refusal shows inline, success clears the headline.
  import { KINDS, pitch } from '../src/api.js';

  let { api, run, onpitched } = $props();
  let kind = $state('news');
  let headline = $state('');
  let error = $state('');
  let busy = $state(false);

  async function submit() {
    const h = headline.trim();
    if (!h) return void (error = 'Give the pitch a headline.');
    if (Array.from(h).length > 300) return void (error = 'Headlines are at most 300 characters.');
    busy = true;
    let made = null;
    error = await run(async () => (made = await pitch(api, kind, h)));
    busy = false;
    if (!error) ((headline = ''), onpitched?.(made));
  }
</script>

<div class="card stack" data-part="pitch">
  <h3>Pitch a story</h3>
  <li-select label="Kind" data-field="kind" value={kind} onchange={(e) => (kind = e.detail?.value || 'news')}>
    {#each KINDS as k (k)}<li-option value={k}>{k}</li-option>{/each}
  </li-select>
  <li-input label="Headline" data-field="headline" value={headline} error={error} required
    oninput={(e) => ((headline = e.currentTarget.value ?? ''), (error = ''))}></li-input>
  <div class="row"><li-button data-act="pitch" variant="primary" disabled={busy} onclick={submit}>Pitch</li-button></div>
</div>
