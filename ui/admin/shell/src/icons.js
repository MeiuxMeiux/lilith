// Admin icon set: one 24-unit grid, one stroke (round caps and joins, no fill), drawn
// as path data only, so the shell renders <path d> and never evaluates markup. Colour
// is currentColor, so a skin's accent tokens theme every glyph. A nav entry, space or
// group gets its manifest `icon` when the name is in this set; otherwise the first
// generic word of its id, label or group that maps here (no product names in this file).

const C = (x, y, r) => `M${x} ${y - r}a${r} ${r} 0 1 0 0 ${2 * r}a${r} ${r} 0 1 0 0 ${-2 * r}Z`;
const SHIELD = 'M12 3 5 6v5c0 4.5 3 8 7 10 4-2 7-5.5 7-10V6Z';

export const ICONS = {
  home: ['M3 11 12 4l9 7', 'M5 10v10h14V10', 'M10 20v-6h4v6'],
  start: [C(12, 12, 9), 'M10 8.5v7l5.5-3.5Z'],
  ready: [SHIELD, 'm9 12 2 2 4-4'],
  page: ['M6 3h8l4 4v14H6Z', 'M14 3v4h4', 'M9 12h6M9 16h6'],
  pencil: ['M4 20h4L19 9l-4-4L4 16Z', 'm13 7 4 4'],
  flag: ['M5 21V4', 'M5 4h12l-2.5 4 2.5 4H5'],
  inbox: ['M3 13h5l1.5 3h5L16 13h5', 'M5.5 5h13L21 13v6H3v-6Z'],
  bus: ['M5 6a3 3 0 0 1 3-3h8a3 3 0 0 1 3 3v11H5Z', 'M5 11h14', 'M12 3v8', 'M7 17v3M17 17v3', 'M8 14h.01M16 14h.01'],
  sun: [C(12, 12, 4), 'M12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4'],
  clock: [C(12, 12, 9), 'M12 7v5l3 2'],
  chart: ['M4 4v16h16', 'M8 16v-5M12 16V8M16 16v-3'],
  people: [C(9, 7.5, 3.5), 'M3 20c0-3.3 2.7-6 6-6s6 2.7 6 6', 'M16 4.5a3.5 3.5 0 0 1 0 6.5', 'M18 14c2 .7 3 2.8 3 6'],
  sign: ['M15 3H6v18h6', 'M15 3l3 3v6', 'M9 8h6M9 12h4', 'm14 21 0-2 5-5 2 2-5 5Z'],
  bulb: ['M9 18h6M10 21h4', 'M12 3a6 6 0 0 0-3.5 10.9c.6.5 1 1.2 1 2.1h5c0-.9.4-1.6 1-2.1A6 6 0 0 0 12 3Z'],
  curtain: ['M3 3h18', 'M5 3v18c3 0 5-4 5-9S8 3 5 3', 'M19 3v18c-3 0-5-4-5-9s2-9 5-9'],
  mail: ['M3 6h18v12H3Z', 'm3 7 9 6 9-6'],
  cart: ['M3 4h2l2.4 11h10.2L20 8H6.2', C(9, 20, 1), C(17, 20, 1)],
  box: ['M12 3 3 7.5v9L12 21l9-4.5v-9Z', 'M3 7.5 12 12l9-4.5', 'M12 12v9'],
  truck: ['M3 6h11v10H3Z', 'M14 10h4l3 3v3h-7', C(7, 17.5, 2), C(17, 17.5, 2)],
  card: ['M3 6h18v12H3Z', 'M3 10h18', 'M7 15h3'],
  refund: ['M4 12a8 8 0 1 0 2.3-5.6', 'M4 4v4h4', 'M12 7.5v9', 'M14.5 9.5H11a1.5 1.5 0 0 0 0 3h2a1.5 1.5 0 0 1 0 3H9.5'],
  calendar: ['M4 5h16v16H4Z', 'M4 10h16', 'M8 3v4M16 3v4', 'M8 14h3'],
  ticket: ['M3 7h18v3a2 2 0 0 0 0 4v3H3v-3a2 2 0 0 0 0-4Z', 'M14 7v10'],
  db: ['M4 6c0-1.7 3.6-3 8-3s8 1.3 8 3-3.6 3-8 3-8-1.3-8-3Z', 'M4 6v12c0 1.7 3.6 3 8 3s8-1.3 8-3V6', 'M4 12c0 1.7 3.6 3 8 3s8-1.3 8-3'],
  pin: ['M12 21s-7-6.2-7-11a7 7 0 0 1 14 0c0 4.8-7 11-7 11Z', C(12, 10, 2.5)],
  badge: ['M3 6h18v13H3Z', C(9, 11.5, 2), 'M6 17c.5-1.3 1.6-2 3-2s2.5.7 3 2', 'M14 11h4M14 15h3'],
  image: ['M3 5h18v14H3Z', 'm3 16 5-5 4 4 3-3 6 6', C(15.5, 9, 1.5)],
  user: [C(12, 8, 4), 'M4 21c0-4 3.6-7 8-7s8 3 8 7'],
  bell: ['M6 16v-5a6 6 0 0 1 12 0v5l2 2H4Z', 'M10 21h4'],
  key: [C(8, 12, 4), 'M12 12h9', 'M18 12v3M21 12v3'],
  palette: ['M12 3a9 9 0 0 0 0 18c1.1 0 1.6-.8 1.3-1.8-.4-1.2.4-2.2 1.7-2.2H18a3 3 0 0 0 3-3c0-6-4-11-9-11Z', 'M7.5 11h.01M10 7h.01M15 7.5h.01'],
  type: ['M5 6V4h14v2', 'M12 4v16', 'M9 20h6'],
  leaf: ['M5 19C5 10 10 4 20 4c0 10-6 15-15 15Z', 'm5 19 8-8'],
  plug: ['M9 3v5M15 3v5', 'M6 8h12v3a6 6 0 0 1-12 0Z', 'M12 17v4'],
  sliders: ['M4 7h10M18 7h2', 'M4 17h4M12 17h8', 'M16 5v4', 'M10 15v4'],
  coins: [C(9, 7, 4), 'M5 7v4c0 2.2 1.8 4 4 4', C(15, 15, 4), 'M13 7.5a4 4 0 0 1 2 3.5'],
  shield: [SHIELD, C(12, 10.5, 2.2), 'M8.5 16.5c.7-1.4 2-2.1 3.5-2.1s2.8.7 3.5 2.1'],
  globe: [C(12, 12, 9), 'M3 12h18', 'M12 3c2.5 2.5 3.5 5.5 3.5 9s-1 6.5-3.5 9c-2.5-2.5-3.5-5.5-3.5-9s1-6.5 3.5-9Z'],
  gear: [C(12, 12, 3), C(12, 12, 6.5), 'M12 2v3M12 19v3M2 12h3M19 12h3M4.9 4.9 7 7M17 17l2.1 2.1M4.9 19.1 7 17M17 7l2.1-2.1'],
  star: ['M12 3l2.8 5.7 6.2.9-4.5 4.4 1 6.2L12 17.3l-5.5 2.9 1-6.2L3 9.6l6.2-.9Z'],
  grid: ['M4 4h7v7H4ZM13 4h7v7h-7ZM4 13h7v7H4ZM13 13h7v7h-7Z'],
  menu: ['M4 7h16M4 12h16M4 17h16'],
  search: [C(10.5, 10.5, 6.5), 'm15.5 15.5 5 5'],
  exit: ['M14 4h5v16h-5', 'M10 8l-4 4 4 4', 'M6 12h10'],
};

// Generic words (ids, labels, group names) to icon names. Whole ids first, then words.
const WORDS = {
  home: 'home', dashboard: 'home', overview: 'home',
  start: 'start', started: 'start', onboarding: 'start', welcome: 'start',
  ready: 'ready', readiness: 'ready', health: 'ready', checks: 'ready',
  page: 'page', pages: 'page', docs: 'page', content: 'page',
  editorial: 'pencil', posts: 'pencil', blog: 'pencil', write: 'pencil',
  moderation: 'flag', flags: 'flag', held: 'inbox', inbox: 'inbox', queue: 'inbox',
  trip: 'bus', trips: 'bus', run: 'bus', runs: 'bus', routes: 'bus', charter: 'bus', fleet: 'bus',
  dayof: 'sun', today: 'sun', day: 'sun', shifts: 'clock', hours: 'clock',
  reports: 'chart', report: 'chart', funnels: 'chart', funnel: 'chart', leads: 'chart', stats: 'chart', analytics: 'chart', insights: 'chart',
  people: 'people', families: 'people', household: 'people', members: 'people', users: 'people', clients: 'people', kids: 'people',
  waiver: 'sign', waivers: 'sign', consent: 'sign', forms: 'sign', contracts: 'sign',
  ideas: 'bulb', roadmap: 'bulb', curtain: 'curtain', launch: 'curtain',
  mail: 'mail', email: 'mail', messages: 'mail', newsletter: 'mail',
  orders: 'cart', counter: 'cart', cart: 'cart', shop: 'cart', store: 'cart',
  catalog: 'box', stock: 'box', products: 'box', inventory: 'box',
  fulfilment: 'truck', fulfillment: 'truck', shipping: 'truck', delivery: 'truck',
  payments: 'card', finance: 'card', billing: 'card', invoices: 'card', unpaid: 'card',
  refunds: 'refund', refund: 'refund',
  booking: 'calendar', bookings: 'calendar', calendar: 'calendar', schedule: 'calendar', events: 'calendar', requests: 'calendar',
  tickets: 'ticket', support: 'ticket', backups: 'db', backup: 'db', data: 'db',
  visits: 'pin', pickups: 'pin', places: 'pin', locations: 'pin', stops: 'pin',
  crew: 'badge', staff: 'badge', team: 'badge', drivers: 'badge',
  media: 'image', images: 'image', gallery: 'image', photos: 'image',
  account: 'user', profile: 'user', notify: 'bell', notifications: 'bell', alerts: 'bell',
  keys: 'key', licences: 'key', licenses: 'key', budgets: 'key', secrets: 'key', skins: 'palette', appearance: 'palette', themes: 'palette',
  fonts: 'type', typography: 'type', seasons: 'leaf', 'plugin-settings': 'sliders', plugins: 'plug', plugin: 'plug',
  costs: 'coins', spend: 'coins', usage: 'coins', roles: 'shield', permissions: 'shield', access: 'shield',
  site: 'globe', website: 'globe', domain: 'globe', seo: 'globe', settings: 'gear', config: 'gear',
};

const words = (s) => (typeof s === 'string' ? s.toLowerCase().split(/[^a-z0-9]+/).filter(Boolean) : []);

/** Icon name for free text (an id, label or group); '' when no word maps. */
export function iconWord(...texts) {
  for (const t of texts) {
    const whole = typeof t === 'string' ? t.toLowerCase().replace(/\s+/g, '-') : '';
    if (Object.hasOwn(WORDS, whole)) return WORDS[whole];
    for (const w of words(t)) if (Object.hasOwn(WORDS, w)) return WORDS[w];
  }
  return '';
}

/** Icon name for an entry or space: its own `icon` when known, else from id, label, group. */
export function iconFor(e) {
  if (!e) return '';
  if (e.icon && Object.hasOwn(ICONS, e.icon)) return e.icon;
  return iconWord(e.id, e.label, e.sub, e.group);
}

/** Path list for a name; [] when unknown (callers fall back to a letter tile). */
export const paths = (name) => (Object.hasOwn(ICONS, name ?? '') ? ICONS[name] : []);
