// Plain words for the booking panel: views, filters, statuses, actions and refusals.
export const VIEWS = [
  { value: 'requests', label: 'Requests' },
  { value: 'calendar', label: 'Calendar' },
  { value: 'availability', label: 'Availability' },
  { value: 'setup', label: 'Setup' },
  { value: 'words', label: 'Mail words' },
];
export const FILTERS = [
  { value: 'open', label: 'Open' },
  { value: 'new', label: 'New' },
  { value: 'held', label: 'Held' },
  { value: 'accepted', label: 'Accepted' },
  { value: 'declined', label: 'Declined' },
  { value: 'cancelled', label: 'Cancelled' },
  { value: 'expired', label: 'Expired' },
  { value: 'all', label: 'All' },
];
export const STATUS = { new: 'New', held: 'Held', accepted: 'Accepted', declined: 'Declined', cancelled: 'Cancelled', expired: 'Expired' };
export const ACTION = { accept: 'Accept', hold: 'Hold', decline: 'Decline', cancel: 'Cancel booking', reply: 'Reply', note: 'Add note', fix: 'Change details', details: 'Details' };
export const DONE = { accept: 'Accepted', hold: 'Held', decline: 'Declined', cancel: 'Cancelled', note: 'Note added to', reply: 'Replied to' };
export const KIND = { accepted: 'Booked', held: 'Held', gig: 'Gig', blocked: 'Blocked' };

/** Rows for a filter: open = new and held; all = every status. */
export function shown(all, f) {
  if (f === 'all') return all;
  if (f === 'open') return all.filter((r) => r.status === 'new' || r.status === 'held');
  return all.filter((r) => r.status === f);
}
export const empty = (f) => (f === 'open' ? 'Nothing waiting on you.' : `No ${(STATUS[f] ?? 'matching').toLowerCase()} requests.`);

export const NO_ACCESS = 'No access. Your role cannot see booking requests (needs intake.read).';
export const CLASH = 'That day is already booked. Switch on the override to book it anyway.';
export const SHORT = 'That is shorter than your shortest booking. Switch on the override to book it anyway.';
/** One switch per question; each says what it overrides and answers nothing else. */
export const OVERRIDES = [
  { kind: 'taken', field: 'override', label: 'Two bookings this day, I know' },
  { kind: 'short', field: 'override-short', label: 'Shorter than my minimum, I know' },
];
/** Which of them a refusal asks. */
export const asks = (e) => (e?.body?.error === 'intake.too_short' ? 'short' : 'taken');
/** The words for a refusal the owner may override. */
export const clashText = (e) => (e?.body?.error === 'intake.too_short' ? SHORT : CLASH);

const BAD = {
  'intake.illegal': 'That request has already moved on; reload to see where it stands.',
  'intake.unknown': 'That request is gone.',
  'intake.taken': CLASH,
  'intake.day_full': CLASH,
  'intake.too_short': SHORT,
  'intake.bad_status': 'That filter is not known.',
  'intake.invalid': 'That change is not allowed here; reload and pick again.',
};

/** Words for a failed call: 403 is No access (or the action needs intake.manage). */
export function why(e, acting = false) {
  if (e?.kind && e.kind !== 'http') return e.message;
  if (e?.status === 403) return acting ? 'Your role can read requests but not act on them (needs intake.manage).' : NO_ACCESS;
  const code = typeof e?.body?.error === 'string' ? e.body.error : '';
  return BAD[code] ?? (code || e?.message || 'That did not save.');
}

/** Words for a failed calendar-link mint. */
export function feedWhy(e) {
  if (e?.status === 403) return 'Your role cannot share the calendar (needs calendar.manage).';
  if (e?.status === 404) return 'The calendar feed is not on for this site.';
  return why(e);
}
