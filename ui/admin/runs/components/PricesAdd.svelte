<script>
  // A new promo, coupon or add-on (A1-08). A coupon's code is shown once after it is made: the
  // server keeps only its hash, so this is the one time to copy it.
  import { why } from '../src/api.js';
  import { checkNew, CKINDS, create, KINDS } from '../src/prices_api.js';

  let { api, onadded = () => {} } = $props();
  const WHAT = [{ value: 'promos', label: 'Promo' }, { value: 'coupons', label: 'Coupon' }, { value: 'addons', label: 'Add-on' }];
  let what = $state('promos');
  let f = $state({ kind: 'off' });
  let bad = $state({});
  let error = $state('');
  let code = $state('');
  let busy = $state(false);
  const set = (k) => (e) => (f[k] = e.detail?.value ?? '');

  async function add() {
    error = ''; code = '';
    const c = checkNew(what, f);
    bad = c.err || {};
    if (c.err) return;
    busy = true;
    try {
      await create(api, what, c.body);
      if (what === 'coupons') code = c.body.code;
      onadded(`${WHAT.find((w) => w.value === what).label} added.`);
      f = { kind: f.kind }; bad = {};
    } catch (e) { error = why(e); } finally { busy = false; }
  }
</script>

<div class="sub" data-add>
  <h3>Add one</h3>
  <li-segmented label="Kind of rule" data-field="what" value={what} options={WHAT} onchange={(e) => { what = e.detail?.value ?? 'promos'; bad = {}; code = ''; if (what === 'coupons' && f.kind === 'fixed') f.kind = 'off'; }}></li-segmented>
  <div class="row">
    {#if what === 'coupons'}
      <li-input label="Code" data-field="code" value={f.code ?? ''} error={bad.code || ''} onchange={set('code')}></li-input>
    {:else}
      <li-input label="Name" data-field="name" value={f.name ?? ''} error={bad.name || ''} onchange={set('name')}></li-input>
    {/if}
    {#if what !== 'addons'}
      <li-segmented label="Type" data-field="kind" value={f.kind} options={what === 'coupons' ? CKINDS : KINDS} onchange={set('kind')}></li-segmented>
    {/if}
    <li-input label={what === 'addons' ? 'Price, $' : f.kind === 'pct' ? 'Percent' : 'Amount, $'} data-field="value" value={f.value ?? ''} error={bad.value || ''} onchange={set('value')}></li-input>
    {#if what !== 'promos'}
      <li-input label={what === 'coupons' ? 'Most uses (empty = no limit)' : 'Most per trip (empty = no limit)'} data-field="max" value={f.max ?? ''} error={bad.max || ''} onchange={set('max')}></li-input>
    {/if}
    {#if what === 'coupons'}
      <li-switch label="Adds to the sibling discount" data-field="stacks" checked={!!f.stacks} onchange={(e) => (f.stacks = !!e.detail?.checked)}></li-switch>
    {/if}
  </div>
  <li-button variant="primary" data-act="add" disabled={busy} onclick={add}>Add</li-button>
  {#if code}<p class="ok" role="status" data-code>Coupon code <strong>{code}</strong>. Copy it now: it is not shown again.</p>{/if}
  {#if error}<p class="err" role="alert">{error}</p>{/if}
</div>
