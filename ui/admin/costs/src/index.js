// li-admin-costs entry: registers the kit and the cost dashboard's custom elements
// (li-admin-costs, li-cost-chart). Data: K1-08 ledger rows, S5-01 op counts, pasted CI report.
import '../../../kit/src/index.js';
import '../components/Costs.svelte';

export { THRESHOLDS, badge, cents, dollars, level, num, percent } from './money.js';
export { KINDS, caps, kindOf, live, totals } from './ledger.js';
export { bounds, elapsed, forecast, monthOf } from './forecast.js';
export { MAX_REPORT, parseCiReport } from './ci.js';
export { COSTS, KEYS_HREF, load, meters } from './model.js';
