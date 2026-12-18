<script>
  // Overview (A1-06): the owner's week on one phone screen. Five numbers summed from the same
  // tables as the other views (each opens its report), then the next five trips and how full.
  import { money, why } from '../src/api.js';
  import { overview, when } from '../src/overview.js';

  let { api, w, nowMs, go = () => {} } = $props();
  let v = $state(null);
  let error = $state('');
  let seq = 0;
  $effect(() => {
    const n = ++seq;
    v = null;
    overview(api, w, nowMs).then((x) => n === seq && ((v = x), (error = '')), (e) => n === seq && (error = why(e)));
  });
  const plural = (k, one, many = `${one}s`) => `${k} ${k === 1 ? one : many}`;
  const tiles = (t) => [
    { key: 'seats', to: 'runs', big: String(t.seats), says: t.seats ? 'seats filled' : 'No seats booked yet' },
    { key: 'money', to: 'money', big: money(t.money), says: t.money ? 'money in' : 'No money in yet' },
    { key: 'due', to: 'money', big: money(t.due), says: t.due ? `still due on ${plural(t.dueSeats, 'seat')}` : 'Nothing is owed' },
    { key: 'checks', to: 'checks', big: String(t.checks), says: t.checks ? `${t.checks === 1 ? 'seat is' : 'seats are'} missing a check` : 'Every check is done' },
    { key: 'waiting', to: 'waitlist', big: String(t.waiting), says: t.waiting ? `on a waitlist` : 'Nobody is waiting' },
  ];
</script>

<div class="stack" data-overview>
  {#if error}
    <p class="err" data-error>{error}</p>
  {:else if !v}
    <p class="note">Loading the overview.</p>
  {:else}
    <ul class="tiles" aria-label="This period">
      {#each tiles(v.totals) as t (t.key)}
        <li class="card" data-tile={t.key}>
          <li-button variant="ghost" data-go={t.to} onclick={() => go(t.to)}><span class="big">{t.big}</span> <span class="note">{t.says}</span></li-button>
        </li>
      {/each}
    </ul>
    <h3>Next trips</h3>
    {#if v.trips.length}
      <ul class="trips" aria-label="Next trips" data-trips>
        {#each v.trips as r (r.id)}
          <li data-trip={r.id} class:full={r.seats && r.taken >= r.seats}>
            <span>{when(r.starts, r.tz)}</span> <span class="note">{r.title}</span>
            <span class="grow"></span>
            <span data-full>{r.seats && r.taken >= r.seats ? 'Full' : `${r.taken} of ${r.seats}`}</span>
          </li>
        {/each}
      </ul>
    {:else}
      <p class="note" data-empty>No trips coming up. Make some from a template in Runs.</p>
    {/if}
  {/if}
</div>
