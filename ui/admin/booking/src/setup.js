// Booking setup (BK-09): the preset the booking runs on, switched in one tap and undone.
// GET  /p/intake/admin/booking/setup      -> {current, zone, alternatives, history, can_undo}
// POST /p/intake/admin/booking/setup      {to} -> {current}   (intake.manage + CSRF)
// POST /p/intake/admin/booking/setup/undo {}   -> {current}
import { need } from './api.js';

export const SETUP = '/p/intake/admin/booking/setup';
const str = (v) => (typeof v === 'string' ? v : '');
const list = (v) => (Array.isArray(v) ? v : []);
const choice = (c) => ({ id: str(c?.id), title: str(c?.title), sentence: str(c?.sentence), why: str(c?.why) });

/** The setup as the panel keeps it (at most 4 alternatives, 20 trail rows). */
export function setupView(v) {
  return {
    current: choice(v?.current),
    zone: str(v?.zone) || 'UTC',
    alternatives: list(v?.alternatives).slice(0, 4).map(choice),
    history: list(v?.history).slice(0, 20).map((h) => ({ seq: Number.isSafeInteger(h?.seq) ? h.seq : 0, kind: h?.kind === 'undo' ? 'undo' : 'switch', title: str(h?.title), actor: str(h?.actor), at_ms: Number.isSafeInteger(h?.at_ms) ? h.at_ms : 0 })),
    can_undo: v?.can_undo === true,
  };
}

export const setup = async (api) => setupView(await need(api).get(SETUP));
export const switchSetup = async (api, to) => choice((await need(api).post(SETUP, { to: String(to) }))?.current);
export const undoSetup = async (api) => choice((await need(api).post(`${SETUP}/undo`, {}))?.current);

/** The viewer's zone (the browser's), UTC when unknown. */
export const viewerZone = () => {
  try {
    return Intl.DateTimeFormat().resolvedOptions().timeZone || 'UTC';
  } catch {
    return 'UTC';
  }
};

/** Wall time `ms` in `zone` (24 h, with the weekday); the raw ISO time if the zone is unknown. */
export function wall(ms, zone) {
  try {
    return new Intl.DateTimeFormat('en-GB', { timeZone: zone, weekday: 'short', hour: '2-digit', minute: '2-digit', hour12: false }).format(ms);
  } catch {
    return new Date(ms).toISOString().slice(11, 16);
  }
}

/** The venue-vs-viewer line, or '' when both are the same zone (nothing to explain). */
export function zoneLine(venue, viewer, now = Date.now()) {
  if (!venue || !viewer || venue === viewer) return '';
  return `Times are the venue's (${venue}): ${wall(now, venue)} there is ${wall(now, viewer)} where you are (${viewer}).`;
}
