<svelte:options customElement={{ tag: 'li-admin-plugins', shadow: 'open', extend: kit(css) }} />

<script>
  // li-admin-plugins: the plugins and packs panel. Lists the compiled plugins (one
  // li-plugin-card each) and, below, installed packs with upload (li-admin-packs). The
  // shell hands it `.api`; a card's change refreshes the whole list so dependency hints
  // stay true. A change or a pack install also fires document `li-nav-changed` so the
  // shell's nav picks up (or drops) the plugin's panel without a reload. Nothing here
  // stores anything in web storage.
  import { kit } from '../../../kit/src/host.js';
  import { plugins } from '../src/api.js';
  import css from './plugins.css?inline';
  import './PluginCard.svelte';
  import './Packs.svelte';

  let { api = null } = $props();
  let all = $state([]);
  let loaded = $state(false);
  let err = $state('');

  async function refresh() {
    if (!api) return;
    try {
      all = await plugins(api);
      err = '';
    } catch (e) {
      err = e.message;
    } finally {
      loaded = true;
    }
  }

  const changed = () => (document.dispatchEvent(new Event('li-nav-changed')), refresh());

  $effect(() => {
    refresh();
  });
</script>

<section class="stack" aria-labelledby="h">
  <h2 id="h">Plugins</h2>
  <p class="note">Plugins are compiled into this product. Turning one off hides it and keeps all of its data.</p>
  {#if all.length}
    <div class="stack" role="list" aria-label="Compiled plugins">
      {#each all as p (p.id)}
        <div role="listitem"><li-plugin-card {api} plugin={p} {all} onplugin-changed={changed}></li-plugin-card></div>
      {/each}
    </div>
  {:else if loaded && !err}
    <p class="note" role="status">No plugins are compiled into this product.</p>
  {/if}
  {#if err}<p class="err" role="alert">{err}</p>{/if}
  <li-admin-packs {api} onpack-installed={changed}></li-admin-packs>
</section>
