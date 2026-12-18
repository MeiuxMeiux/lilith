<script>
  // The publish checklist (desk.review): each line passes or fails; a failing blocking line
  // explains why it stops a publish, a failing advisory line only warns. Details are text.
  let { checks = [] } = $props();
  const LABEL = { headline: 'Headline', words: 'Length', splash: 'Splash image', byline: 'Byline', affiliate: 'Affiliate links', email: 'No email', phone: 'No phone', momus: 'Prose review' };
  const say = (c) => (c.ok ? 'Passes' : c.blocking ? `Blocks publish: ${c.detail || 'not met'}` : `Advice: ${c.detail || 'worth a look'}`);
</script>

<div class="card stack" data-part="checklist">
  <h3>Publish checklist</h3>
  <ul class="list stack">
    {#each checks as c (c.id)}
      <li data-check={c.id} data-ok={c.ok} data-blocking={c.blocking && !c.ok}>
        <span class="tag">{c.ok ? 'ok' : c.blocking ? 'blocked' : 'advice'}</span>
        <strong>{LABEL[c.id] ?? c.id}</strong>
        <span class={c.ok ? 'note' : c.blocking ? 'err' : 'note'} data-why>{say(c)}</span>
      </li>
    {/each}
  </ul>
</div>
