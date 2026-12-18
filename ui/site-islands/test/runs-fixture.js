// Nocturne runs fixture in the runs plugin's real shapes (web_public.rs: GET runs -> a Summary
// list inside { ok, data }), shared by the runs tests. `env` wraps data like the plugin does.
export const env = (data) => ({ ok: true, data });
const S = (id, day, starts, left, promo) => ({ id, day, starts_ms: starts, ends_ms: starts + 14_400_000, tz: 'America/New_York', capacity: 10, seats_left: left, list_cents: 12000, promo: promo ? 'launch special' : null, price_cents: promo ? 10000 : 12000 });
export const RUNS = () => [
  S('r2', '2026-01-04', 1767546000000, 2, true),
  S('r1', '2026-01-04', 1767528000000, 6, false),
  S('r3', '2026-01-05', 1767614400000, 0, false),
  { id: 'bad id!', day: 'Junk' },
];
