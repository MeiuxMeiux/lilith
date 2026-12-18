// The outbox the owner can read: filter by status, search subject or the (masked) address,
// a plain reason for every held or failed row, and CSV of the rows on screen. Addresses
// stay exactly as the API returned them (masked unless the role may read them).
import { csv, href } from '../../reports/src/csv.js';

/** Rows per GET /admin/outbox (plugins/mail PAGE): a full page means older mail is cut. */
export const PAGE = 50;
export const STATES = [
  { value: 'all', label: 'All' },
  { value: 'waiting', label: 'Waiting' },
  { value: 'sent', label: 'Sent' },
  { value: 'held', label: 'Held' },
  { value: 'failed', label: 'Failed' },
];
const WORD = { queued: 'Waiting', sending: 'Sending', sent: 'Sent', held: 'Held', failed: 'Failed' };
export const word = (s) => WORD[s] ?? `Unknown (${s || 'no status'})`;
const group = (s) => (s === 'queued' || s === 'sending' ? 'waiting' : s);

/** Why a mail did not leave (or is still waiting), in plain words; '' when it was sent. */
export function reason(m) {
  const e = String(m.error ?? '').toLowerCase();
  if (m.status === 'sent') return '';
  if (m.status === 'queued' || m.status === 'sending') return 'Waiting for the next send run (about a minute).';
  if (e.includes('test mode')) return 'Test mode is on, so mail only goes to the allowlisted test addresses.';
  if (e.includes('ledger') || e.includes('cap')) return 'The spending cap stopped it. Paid sending starts at a $0 cap until it is raised.';
  if (e.includes('suppress')) return 'This address asked for no mail or bounced before, so it is skipped.';
  if (e.includes('capability')) return 'Sending mail is not switched on for this site.';
  if (m.status === 'held') return `Held for a person to check${m.error ? `: ${m.error}` : '.'}`;
  if (m.status === 'failed') return `The mail service refused it${m.error ? `: ${m.error}` : '.'}`;
  return `This status is not known here${m.error ? `: ${m.error}` : '.'}`;
}

/** Rows for a status filter and a search over subject and address. */
export function shown(rows, state = 'all', q = '') {
  const words = String(q).toLowerCase().split(/\s+/).filter(Boolean);
  return rows.filter((m) => (state === 'all' || group(m.status) === state) && words.every((w) => `${m.subject} ${m.to}`.toLowerCase().includes(w)));
}

const table = (rows) => ({ cols: ['Subject', 'To', 'Stream', 'Status', 'Why'], rows: rows.map((m) => [m.subject, m.to, m.stream, word(m.status), reason(m)]) });
export const csvText = (rows) => csv(table(rows));
export const csvHref = (rows) => href(table(rows));
