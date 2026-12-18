// Plain words for the events panel: filters, kinds, statuses and how a failure reads.
export const FILTERS = [
  { value: 'upcoming', label: 'Upcoming' },
  { value: 'draft', label: 'Drafts' },
  { value: 'announced', label: 'Announced' },
  { value: 'cancelled', label: 'Cancelled' },
  { value: 'past', label: 'Past' },
  { value: 'all', label: 'All' },
];
export const KIND = { gig: 'Gig', radio: 'Radio', residency: 'Residency', private: 'Private' };
export const STATUS = { draft: 'Draft', announced: 'Announced', cancelled: 'Cancelled', past: 'Past' };
export const EMPTY = {
  upcoming: 'No upcoming dates. Add one above.',
  all: 'No events yet. Add one above.',
};
export const empty = (f) => EMPTY[f] ?? `No ${(STATUS[f] ?? f).toLowerCase()} events.`;

export const NO_ACCESS = 'No access. Your role cannot edit events (needs events.edit).';
export const NO_VENUE = 'Adding venues needs events.manage; pick an existing venue or type the city.';
export const NO_VENUE_EDIT = 'Editing venues needs events.manage.';
export const VIEWS = [
  { value: 'events', label: 'Events' },
  { value: 'venues', label: 'Venues' },
];

/** The server's refusal codes ("title or city", "times", ...) in plain words. */
const BAD = {
  'title or city': 'Give it a title (and keep the title and city under 300 characters).',
  times: 'The end is before the start.',
  tz: 'That time zone is not known.',
  'ticket_url must be https': 'The ticket link must start with https://.',
  'notes too long': 'Private notes are too long.',
  flyer_media_id: 'That flyer is not a media item.',
  'venue text': 'Give the venue a name (under 300 characters).',
  'venue url must be https': 'The venue link must start with https://.',
};

/** Words for a failed call: 403 is No access, 400 maps the server's code, else its message. */
export function why(e, at = '') {
  if (e?.kind && e.kind !== 'http') return e.message;
  if (e?.status === 403) return at === 'venue' ? NO_VENUE : at === 'venue-edit' ? NO_VENUE_EDIT : NO_ACCESS;
  if (e?.status === 404 && at === 'venue-edit') return 'That venue is gone. Reload the page.';
  const code = typeof e?.body?.error === 'string' ? e.body.error : '';
  if (e?.status === 400 && code) return BAD[code] ?? code;
  return e?.message || 'That did not save.';
}
