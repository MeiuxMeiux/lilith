// MSG-04 compliance help (GET /p/sms/admin/help[?sender=..], sms.manage): who registers (the
// client, never us), every guide, and `kind` = the guide id the sender matches (null with none).
// Text only: rendered as text, never as HTML.
import { need } from './api.js';

export const HELP = '/p/sms/admin/help';
const str = (v) => (typeof v === 'string' ? v : '');
const list = (v) => (Array.isArray(v) ? v : []);
const guide = (g) => ({ id: str(g?.id), title: str(g?.title), applies: str(g?.applies), steps: list(g?.steps).map(str).filter(Boolean) });

/** The help, for `sender` when one is given (trimmed; blank = none). */
export async function help(api, sender = '') {
  const s = str(sender).trim();
  const d = await need(api).get(s ? `${HELP}?sender=${encodeURIComponent(s)}` : HELP);
  const guides = list(d?.guides).map(guide).filter((g) => g.id && g.title);
  const kind = guides.some((g) => g.id === d?.kind) ? d.kind : '';
  return { who: str(d?.who), kind, guides };
}

/** The status line after a check. */
export const verdict = (h) => {
  const g = h.guides.find((x) => x.id === h.kind);
  return g ? `This sender needs: ${g.title}.` : 'Type a sender number to see which registration it needs.';
};
