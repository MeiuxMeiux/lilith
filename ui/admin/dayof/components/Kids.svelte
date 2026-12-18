<script>
  // Kid chips. Helper: names only (read-only). Supervisor: tap a chip = checked in for the
  // picked leg (tap again to undo); badges for allergy flags, paid state and unmet required
  // checks; a checked-in kid gets "Check out" (opens the pickup sheet).
  import { PAID } from '../src/api.js';
  let { kids = [], leg = '', sup = false, ontoggle, oncheckout } = $props();
</script>

<ul class="kids" aria-label="Kids">
  {#each kids as k (k.id)}
    {@const st = k.checks[leg]}
    <li class="kid" class:in={st === 'in'} class:out={st === 'out'} data-kid={k.id}>
      {#if sup}
        <li-button variant="secondary" data-act="check" pressed={st === 'in'} disabled={st === 'out'} onclick={() => ontoggle(k)}>
          {k.name}{st === 'in' ? ': in' : st === 'out' ? ': gone home' : ''}
        </li-button>
        <span class="badges">
          {#if k.allergy.length}<span class="badge alert" data-allergy>Allergy: {k.allergy.join(', ')}</span>{/if}
          <span class="badge" class:warn={k.paid !== 'paid'} data-paid>{PAID[k.paid]}</span>
          {#if k.unmet.length}<span class="badge warn" data-unmet>Needs: {k.unmet.join(', ')}</span>{/if}
        </span>
        {#if st === 'in'}<li-button variant="ghost" data-act="checkout" onclick={() => oncheckout(k)}>Check out</li-button>{/if}
      {:else}
        <span class="name">{k.name}</span>
      {/if}
    </li>
  {:else}
    <li class="muted">No kids booked on this trip.</li>
  {/each}
</ul>
