// Mail words (DS-111): the saved words for each booking action, with fill-ins. Saved in the
// intake settings as `mail_words.{action}_{subject|text}`; an empty or missing value means
// the plain default below. Fill-ins are `{first}`, `{date}`, `{time}`, `{zone}`,
// `{hold_days}`, `{venue}`; an unknown `{word}` is left as written so a typo shows.
export const ACTIONS = ['accept', 'hold', 'decline', 'cancel'];
export const FILLINS = ['first', 'date', 'time', 'zone', 'hold_days', 'venue'];

const HI = 'Hi {first},\n\n';
const BYE = '\n\nThanks,\n';
export const DEFAULTS = {
  accept: { subject: 'Confirmed: {date}', text: `${HI}Good news: {date} is booked for you. I will be in touch with the details.${BYE}` },
  hold: { subject: 'Holding {date}', text: `${HI}I am holding {date} for you for {hold_days} days while we sort out the details.${BYE}` },
  decline: { subject: 'About {date}', text: `${HI}Thank you for asking. I cannot take {date}, sorry. I hope we can work together another time.${BYE}` },
  cancel: { subject: 'Cancelled: {date}', text: `${HI}I am sorry, but the booking for {date} is cancelled.${BYE}` },
  reply: { subject: 'Re: your request for {date}', text: `${HI}${BYE}` },
};

const str = (v) => (typeof v === 'string' ? v : '');

/** Replace each known `{word}` with `vars[word]`; unknown words stay as written. */
export function fill(t, vars) {
  return str(t).replace(/\{([a-z_]+)\}/g, (all, k) => (FILLINS.includes(k) && vars[k] != null ? String(vars[k]) : all));
}

/** The words for `action`: the saved ones when set, else the default. */
export function words(action, saved = {}) {
  const d = DEFAULTS[action] ?? DEFAULTS.reply;
  if (!ACTIONS.includes(action)) return { ...d };
  const s = saved && typeof saved === 'object' ? saved : {};
  const pick = (k) => (str(s[`${action}_${k}`]).trim() ? s[`${action}_${k}`] : d[k]);
  return { subject: pick('subject'), text: pick('text') };
}

/** The editor model: every action's words as shown (saved, else default). */
export const model = (saved) => Object.fromEntries(ACTIONS.map((a) => [a, words(a, saved)]));

/** The settings object to save: a value equal to the default is stored empty (= default). */
export function flat(m) {
  const out = {};
  for (const a of ACTIONS) {
    for (const k of ['subject', 'text']) {
      const v = str(m?.[a]?.[k]);
      out[`${a}_${k}`] = v === DEFAULTS[a][k] || !v.trim() ? '' : v.slice(0, k === 'subject' ? 300 : 4000);
    }
  }
  return out;
}
