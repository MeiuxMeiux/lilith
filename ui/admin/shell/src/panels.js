// Lazy panels (H-01). The shell bundle keeps the kit, the shell and the nav eager; each
// ui/admin/<pkg> panel module is a separate hashed chunk, imported the first time one of
// its tags is about to mount (PanelHost calls `load(tag)` before createElement). A failed
// import is forgotten so Retry imports again. Plugin panels register their own li-* tags
// in their module; add a row in both tables when a new panel package ships.

/** Package -> dynamic import. Mutable on purpose: tests wrap entries to count imports. */
export const loaders = {
  skins: () => import('../../skins/src/index.js'),
  fonts: () => import('../../fonts/src/index.js'),
  account: () => import('../../account/src/index.js'),
  'plugin-settings': () => import('../../plugin-settings/src/index.js'),
  keys: () => import('../../keys/src/index.js'),
  plugins: () => import('../../plugins/src/index.js'),
  costs: () => import('../../costs/src/index.js'),
  mail: () => import('../../mail/src/index.js'),
  held: () => import('../../held/src/index.js'),
  roles: () => import('../../roles/src/index.js'),
  site: () => import('../../site/src/index.js'),
  community: () => import('../../community/src/index.js'),
  desk: () => import('../../desk/src/index.js'),
  commerce: () => import('../../commerce/src/index.js'),
  sms: () => import('../../sms/src/index.js'),
  seasons: () => import('../../seasons/src/index.js'),
  pages: () => import('../../pages/src/index.js'),
  media: () => import('../../media/src/index.js'),
  tickets: () => import('../../tickets/src/index.js'),
  backups: () => import('../../backups/src/index.js'),
  releases: () => import('../../releases/src/index.js'),
  events: () => import('../../events/src/index.js'),
  booking: () => import('../../booking/src/index.js'),
  roadmap: () => import('../../roadmap/src/index.js'),
  onboarding: () => import('../../onboarding/src/index.js'), // DS-64: first-run checklist on Home
  curtain: () => import('../../curtain/src/index.js'), // DS-94: coming-soon switch + preview links
  coin: () => import('../../coin/src/index.js'), // DS-95: coin show/hide + destination
  visits: () => import('../../visits/src/index.js'), // OH-03: first-party visits dashboard
  waivers: () => import('../../waivers/src/index.js'), // DD-05: waiver versions + signed list
  household: () => import('../../household/src/index.js'), // DD-03: staff household panel
  runs: () => import('../../runs/src/index.js'), // DD-07: trips, templates, bookings
  dayof: () => import('../../dayof/src/index.js'), // DD-09: day-of phone screen
  crew: () => import('../../crew/src/index.js'), // DD-11: crew roster + certs
  readiness: () => import('../../readiness/src/index.js'), // DD-11: setup readiness + guarded switches
  notify: () => import('../../notify/src/index.js'), // DD-11: my notifications
  reports: () => import('../../reports/src/index.js'), // DD-13: run reports
  licences: () => import('../../licences/src/index.js'), // L1-05: license keys, issue once, revoke
  clients: () => import('../../clients/src/index.js'), // Y16-01: private clients registry, revisions + timeline
  funnels: () => import('../../funnels/src/index.js'), // L1-10: funnels, step map, leads, go live
  hearth: () => import('../../hearth/src/index.js'), // HEARTH-03: first-run wizard (/admin/hearth)
  feedback: () => import('./Feedback.svelte'),
};

// Nav tags that are not li-admin-<pkg>.
const ODD = { 'li-media-picker': 'media', 'li-skin-builder': 'skins', 'li-sms-setup': 'sms', 'li-tickets': 'tickets', 'li-backups': 'backups', 'li-releases': 'releases', 'li-events': 'events', 'li-booking': 'booking', 'li-roadmap': 'roadmap' };

/** The package whose module defines `tag`, or '' when no chunk does. */
export function pkgOf(tag) {
  const t = String(tag ?? '');
  if (ODD[t]) return ODD[t];
  if (t.startsWith('li-commerce-')) return 'commerce';
  const m = /^li-admin-([a-z0-9-]+)$/.exec(t);
  return m && Object.hasOwn(loaders, m[1]) ? m[1] : '';
}

const pending = new Map();

/** Import the chunk defining `tag` once. Resolves true when it has a chunk, false if not. */
export function load(tag) {
  const pkg = pkgOf(tag);
  if (!pkg) return Promise.resolve(false);
  if (!pending.has(pkg)) {
    const p = loaders[pkg]().then(
      () => true,
      (e) => {
        pending.delete(pkg);
        throw e;
      },
    );
    pending.set(pkg, p);
  }
  return pending.get(pkg);
}

/** Every panel chunk (tests and tools that need the whole tag set). */
export const loadAll = () => Promise.all(Object.keys(loaders).map((p) => load(`li-admin-${p}`)));
