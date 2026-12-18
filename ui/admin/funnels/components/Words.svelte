<svelte:options customElement={{ tag: 'li-funnel-words', shadow: 'open', extend: kit(css) }} />

<script>
  // li-funnel-words: one variant's words (headline, text, button and, on a sign-up step,
  // the consent line). Plain text only; the page escapes it.
  import { kit } from '../../../kit/src/host.js';
  import { saveCopy, why } from '../src/api.js';
  import css from './funnels.css?inline';

  let { api = null, variant = null, consent = false } = $props();
  const tell = (name) => $host().dispatchEvent(new CustomEvent(name));
  let w = $state({ headline: '', text: '', button: '', consent: '' });
  let busy = $state(false);
  let err = $state('');
  $effect(() => {
    if (variant) w = { headline: variant.headline, text: variant.text, button: variant.button, consent: variant.consent };
  });
  const FIELDS = [['headline', 'Headline'], ['text', 'Text'], ['button', 'Button']];
  async function save() {
    if (!w.headline.trim()) return (err = 'A headline is needed.');
    if (consent && !w.consent.trim()) return (err = 'A sign-up step needs the consent line visitors agree to.');
    busy = true;
    try {
      await saveCopy(api, variant.id, { ...w, consent: consent ? w.consent : '' });
      tell('saved');
    } catch (e) {
      err = why(e);
    }
    busy = false;
  }
</script>

<form class="stack" data-words onsubmit={(e) => (e.preventDefault(), save())}>
  {#each FIELDS as [k, label] (k)}
    <li-input {label} data-field={k} value={w[k]} oninput={(e) => (w[k] = e.currentTarget.value ?? '')}></li-input>
  {/each}
  {#if consent}
    <li-input label="Consent line" data-field="consent" value={w.consent} oninput={(e) => (w.consent = e.currentTarget.value ?? '')}></li-input>
  {/if}
  <div class="row">
    <li-button data-act="save" variant="primary" disabled={busy} onclick={save}>Save words</li-button>
    <li-button data-act="close" variant="secondary" disabled={busy} onclick={() => tell('close')}>Cancel</li-button>
  </div>
  <p class="err" role="alert">{err}</p>
</form>
