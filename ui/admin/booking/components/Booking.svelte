<svelte:options customElement={{ tag: 'li-booking', shadow: 'open', extend: kit(css) }} />

<script>
  // li-booking: the Booking panel (intake request mode). Four views on one li-segmented:
  // Requests (cards by status, actions with a mail preview), Calendar (month + agenda, tap a
  // day to block it, the feed link, busy times from his own calendar), Availability (weekly hours, blackouts, rules) and
  // Setup (the booking preset in one sentence, one-tap alternatives, undo), Mail words (the
  // words each action's mail starts from). The count of new
  // requests is the nav badge: it rides a `li-nav-badge` event ({id, badge}) the shell may
  // pick up, and shows on the Requests view. 403 = No access.
  import { kit } from '../../../kit/src/host.js';
  import { gigs, requests, settings, waiting } from '../src/api.js';
  import { model } from '../src/cal.js';
  import { NO_ACCESS, VIEWS, why } from '../src/words.js';
  import Availability from './Availability.svelte';
  import Busy from './Busy.svelte';
  import Feed from './Feed.svelte';
  import Month from './Month.svelte';
  import Requests from './Requests.svelte';
  import Setup from './Setup.svelte';
  import Words from './Words.svelte';
  import css from './booking.css?inline';

  let { api = null } = $props();
  const me = $host();
  let view = $state('requests');
  let all = $state([]);
  let shows = $state([]);
  let saved = $state({});
  let mode = $state('loading'); // loading | ready | denied
  let err = $state('');
  const count = $derived(waiting(all));
  const views = $derived(VIEWS.map((v) => (v.value === 'requests' && count ? { ...v, label: `Requests (${count})` } : v)));
  const avail = $derived(model(saved));

  async function load() {
    err = '';
    try {
      const [r, s, g] = await Promise.all([requests(api), settings(api).catch(() => ({})), gigs(api)]);
      [all, saved, shows, mode] = [r, s, g, 'ready'];
    } catch (e) {
      if (e?.status === 403) mode = 'denied';
      err = why(e);
    }
  }
  /** Replace one request after an action (the server said where it stands now). */
  const moved = (r) => (all = all.map((x) => (x.id === r.id ? r : x)));
  $effect(() => {
    if (api) load();
  });
  $effect(() => {
    const badge = count ? String(count) : '';
    me.dataset.badge = badge;
    globalThis.dispatchEvent?.(new CustomEvent('li-nav-badge', { detail: { id: 'booking', badge } }));
  });
</script>

<section class="stack" data-booking>
  <h2>Booking</h2>
  {#if mode === 'denied'}
    <p class="err" data-denied>{NO_ACCESS}</p>
  {:else}
    <p class="err" role="alert" data-err>{err}</p>
    <li-segmented label="View" data-view value={view} options={views} onchange={(e) => (view = e.detail.value)}></li-segmented>
    {#if view === 'requests'}
      <Requests {api} {all} hold={avail.hold_days} words={saved.mail_words} onmoved={moved} onreload={load} />
    {:else if view === 'calendar'}
      <Month {api} {all} gigs={shows} {saved} onsaved={(v) => (saved = v)} />
      <Feed {api} />
      <Busy {api} />
    {:else if view === 'setup'}
      <Setup {api} />
    {:else if view === 'words'}
      <Words {api} {saved} onsaved={(v) => (saved = v)} />
    {:else}
      <Availability {api} {saved} onsaved={(v) => (saved = v)} />
    {/if}
  {/if}
</section>
