// lilith-sdk capability names -> one plain sentence each. A manifest lists capabilities
// as strings (crates/lilith-sdk/src/manifest.rs); `egress:<host>` and `storage:<bucket>`
// carry their target, and `[egress]` maps a capability to the hosts it may reach. Kernel-
// only prefixes (vault, secrets, passkeys, auth, budget, ledger) are refused by the SDK,
// so they are worded as a refusal here too. Unknown names still get a sentence.

export const SENTENCES = {
  'store:own': 'Keeps its own data in its own database tables (it cannot read anyone else’s).',
  'http:routes': 'Adds pages or API routes to your site.',
  'admin:panels': 'Adds screens to this admin.',
  'blocks:render': 'Adds content blocks your editors can place on pages.',
  'jobs:run': 'Runs background jobs on a schedule.',
  'events:subscribe': 'Reacts to events in your product, such as a new sign-up.',
  'mcp:tools': 'Offers tools to AI agents you have authorized with a scoped token.',
  'cli:commands': 'Adds commands to the lilith command line.',
  'mail:send': 'Sends email on your behalf.',
  'mail:fetch': 'Reads incoming mail.',
};

export const FORBIDDEN = ['vault:', 'secrets:', 'secret:', 'passkey', 'auth:', 'budget:', 'ledger:'];

const hostsOf = (egress, cap) => (Array.isArray(egress?.[cap]) ? egress[cap].map(String) : []);

/** `{ cap, text }` for one capability of a plugin manifest. */
export function describe(cap, egress = {}) {
  const c = String(cap ?? '');
  const low = c.toLowerCase();
  let text;
  if (FORBIDDEN.some((f) => low.startsWith(f))) text = `Asks for “${c}”, which no plugin may hold; the kernel refuses it.`;
  else if (low.startsWith('egress:')) text = `Connects to ${c.slice(7)} over the internet.`;
  else if (low.startsWith('storage:')) text = `Stores files in the “${c.slice(8)}” storage bucket.`;
  else text = SENTENCES[low] ?? `Uses the “${c}” capability.`;
  const hosts = hostsOf(egress, c);
  if (hosts.length && !low.startsWith('egress:')) text += ` It may only connect to ${hosts.join(', ')}.`;
  return { cap: c, text };
}

/** Every capability of a plugin, in manifest order. */
export const describeAll = (p) => (Array.isArray(p?.capabilities) ? p.capabilities : []).map((c) => describe(c, p.egress));
