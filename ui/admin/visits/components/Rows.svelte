<script>
  // One ranked table (pages, referrers, devices): name + count + share of the range total.
  // Past LIMIT rows it is virtual (src/window.js): only the rows in view are in the DOM,
  // spacer rows keep the scroll height; aria-rowcount/rowindex keep the true positions.
  // Names render as text. The scroller has the themed thin scrollbar (visits.css).
  import { slice } from '../src/window.js';

  let { title = '', name = 'Name', rows = [], total = 0, show = (k) => k, empty = 'Nothing yet.', id = '' } = $props();
  let top = $state(0);
  const win = $derived(slice(rows.length, top));
  const view = $derived(rows.slice(win.start, win.end));
  const nf = new Intl.NumberFormat();
  const share = (n) => (total > 0 ? `${Math.round((n / total) * 100)}%` : '');
</script>

<section class="card stack" data-table={id} aria-labelledby={`${id}-h`}>
  <h3 id={`${id}-h`}>{title}</h3>
  {#if rows.length}
    <div class="scroll" role="table" aria-labelledby={`${id}-h`} aria-rowcount={rows.length + 1} data-virtual={rows.length > view.length ? '' : undefined} onscroll={(e) => (top = e.currentTarget.scrollTop)}>
      <div role="row" class="tr head" aria-rowindex="1">
        <span role="columnheader" class="k">{name}</span><span role="columnheader" class="n">Visits</span><span role="columnheader" class="p">Share</span>
      </div>
      {#if win.before}<div class="gap" data-spacer aria-hidden="true" style:block-size={`${win.before}px`}></div>{/if}
      {#each view as r, i (r.key)}
        <div role="row" class="tr" data-row aria-rowindex={win.start + i + 2}>
          <span role="cell" class="k" title={show(r.key)}>{show(r.key)}</span><span role="cell" class="n">{nf.format(r.n)}</span><span role="cell" class="p">{share(r.n)}</span>
        </div>
      {/each}
      {#if win.after}<div class="gap" data-spacer aria-hidden="true" style:block-size={`${win.after}px`}></div>{/if}
    </div>
  {:else}
    <p class="note" data-empty>{empty}</p>
  {/if}
</section>
