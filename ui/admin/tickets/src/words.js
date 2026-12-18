// Plain words for the tickets panel: chips, dates, and refusals.
export const STATUS = { new: 'New', triaged: 'Triaged', in_progress: 'In progress', resolved: 'Resolved', wontfix: "Won't fix" };
export const KIND = { bug: 'Bug', question: 'Question', idea: 'Idea' };
export const NO_ACCESS = 'Your role cannot view tickets (needs tickets.view).';

const two = (n) => String(n).padStart(2, '0');
/** "2026-11-21 14:05" in local time ('' for 0). */
export function when(ms) {
  if (!ms) return '';
  const d = new Date(ms);
  return `${d.getFullYear()}-${two(d.getMonth() + 1)}-${two(d.getDate())} ${two(d.getHours())}:${two(d.getMinutes())}`;
}

const CODE = {
  too_long: 'That comment is too long. Shorten it and try again.',
  empty: 'Write something first.',
  bad_status: 'That status is not known.',
  not_found: 'Not found: the ticket may be gone.',
  not_idea: 'Only ideas go on the roadmap.',
  roadmap_off: 'The ideas board is turned off.',
};

/** A failed call in plain words; 409 bad_transition names the move. */
export function why(e) {
  if (e?.kind && e.kind !== 'http') return e.message;
  if (e?.status === 403) return 'No access. Your role cannot do this.';
  const b = e?.body ?? {};
  if (b.error === 'bad_transition') return `This ticket can no longer move to ${STATUS[b.to] ?? 'that status'}; it changed elsewhere. Reloaded the latest.`;
  if (CODE[b.error]) return CODE[b.error];
  if (e?.status === 404) return CODE.not_found;
  return e?.message || 'The request failed.';
}
