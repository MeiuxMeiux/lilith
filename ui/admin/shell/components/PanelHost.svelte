<svelte:options
  customElement={{
    tag: 'li-admin-panel',
    shadow: 'open',
    props: { tag: { type: 'String' }, label: { type: 'String' } },
    extend: kit(css),
  }}
/>

<script>
  // li-admin-panel: mounts one panel's custom element (the tag comes from the validated
  // nav model, never raw markup) and is its error boundary. A tag this build does not
  // define shows a "not installed" empty state (a lazy panel chunk is imported first, once,
  // via load(tag); a failed import is an error card whose Retry imports again); a throw while mounting, or a
  // `panel-error` event {message} from the panel, swaps in an error card with Retry.
  // The panel element receives the shell's API client as `.api` before it connects.
  import { kit } from '../../../kit/src/host.js';
  import css from './panel.css?inline';
  import { load } from '../src/panels.js';

  let { tag = '', label = '', api = null } = $props();
  const me = $host();
  let slot = $state();
  let fail = $state('');
  let missing = $state(false);
  let gen = $state(0);
  let ready = $state('');
  let loading = $state(false);

  // Import the tag's chunk before mounting; `ready` names the tag that may mount now.
  $effect(() => {
    void gen;
    const t = tag;
    if (!t || customElements.get(t)) return void ((loading = false), (ready = t));
    ready = '';
    fail = '';
    loading = true;
    let live = true;
    load(t).then(
      () => live && ((loading = false), (ready = t)),
      (e) => live && ((loading = false), (fail = e?.message || 'The panel failed to load.')),
    );
    return () => (live = false);
  });

  $effect(() => {
    void gen;
    if (!slot || !tag || ready !== tag) return;
    fail = '';
    missing = !customElements.get(tag);
    if (missing) return;
    let el;
    try {
      el = document.createElement(tag);
      el.api = api;
      el.setAttribute('data-walkthrough', `panel:${tag}`);
      slot.replaceChildren(el);
    } catch (e) {
      fail = e?.message || 'The panel failed to load.';
      slot.replaceChildren();
      return;
    }
    const onerr = (e) => {
      e.stopPropagation();
      fail = e.detail?.message || 'The panel hit an error.';
      slot.replaceChildren();
    };
    el.addEventListener('panel-error', onerr);
    return () => (el.removeEventListener('panel-error', onerr), slot?.replaceChildren());
  });
</script>

<section class="panel" aria-label={label || tag}>
  {#if loading}
    <div class="state" role="status" aria-busy="true"><p>Loading {label || 'panel'}…</p></div>
  {:else if missing}
    <div class="state" role="status">
      <h2>{label || 'Panel'} is not installed</h2>
      <p>This build of the admin does not include the panel's code. Rebuild the admin with its plugin, or disable the plugin.</p>
    </div>
  {:else if fail}
    <div class="state" role="alert">
      <h2>{label || 'Panel'} stopped working</h2>
      <p>{fail}</p>
      <li-button variant="secondary" onclick={() => gen++}>Retry</li-button>
    </div>
  {/if}
  <div class="mount" bind:this={slot} hidden={loading || missing || !!fail}></div>
</section>
