// BETA-UI-02 seed for the ui/ sweep: every bundled plugin on (so every panel route is in
// the nav) and two published site pages with realistic, wrap-testing copy. All writes go
// through the shell's own client (li-admin-shell.api: CSRF header, session cookie), on a
// stepped-up owner session from rig/owner.js. Fictional "Nocturne" copy only.

const shellApi = (page, method, url, body) =>
  page.evaluate(([m, u, b]) => document.querySelector('li-admin-shell').api[m](u, b), [method, url, body]);

const LONG = 'Late sessions run every night after dusk; check https://nocturne.example/schedule/after-dark/late-sessions-and-encores before you travel.';

const HOME = [
  { kind: 'hero', title: 'Nocturne opens at dusk', text: 'A quiet place for night owls.', cta: { label: 'See the schedule', href: '/about' } },
  { kind: 'heading', level: 2, text: 'What happens after dark' },
  { kind: 'rich_text', spans: [{ text: LONG, marks: [] }] },
  { kind: 'list', ordered: false, items: ['Reading room', 'Listening hour', 'Late tea and a long conversation about nothing in particular'] },
  { kind: 'links', title: 'Find us', items: [{ label: 'About', href: '/about', note: 'Hours and directions' }] },
];
const ABOUT = [
  { kind: 'heading', level: 1, text: 'About Nocturne' },
  { kind: 'rich_text', spans: [{ text: LONG, marks: ['bold'] }] },
  { kind: 'cta', label: 'Back home', href: '/' },
];

async function publish(page, slug, title, blocks) {
  const node = await shellApi(page, 'post', '/admin/api/pages', { parent: '', slug, title });
  const { rev } = await shellApi(page, 'get', `/admin/api/pages/${node.id}`);
  await shellApi(page, 'put', `/admin/api/pages/${node.id}/blocks`, { base_rev: rev, blocks });
  await shellApi(page, 'post', `/admin/api/pages/${node.id}/status`, { to: 'published' });
}

/** Turn every bundled plugin on (echo too: harmless), then publish `/` and `/about`. */
export async function seed(page) {
  const { plugins } = await shellApi(page, 'get', '/admin/api/plugins');
  for (const p of plugins) if (!p.enabled) await shellApi(page, 'put', `/admin/api/plugins/${p.id}`, { enabled: true });
  await publish(page, 'home', 'Home', HOME);
  await publish(page, 'about', 'About', ABOUT);
}

/** Wear `skin` (default variant) via PUT /skin/choice; the next page load shows it. */
export const wear = (page, skin) => shellApi(page, 'put', '/skin/choice', { skin, mode: null });
