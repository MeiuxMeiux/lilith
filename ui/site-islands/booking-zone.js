// Venue time zone for the booking island (DS-109). GET /p/intake/availability answers
// `zones` (owner tz first, then the offered ones) and `tour` ([{from, to, zone}]). The
// zone rides in a hidden `zone` field; picking a date moves it to that date's tour stop
// until the requester picks a chip by hand. Chips (role radio, the themed .li-book-chip)
// show only when there is more than one zone; the note names the zone in plain words.

/** "Central time" for "America/Chicago" (the browser's own name; the id if it has none, a bare "GMT"
 *  or "GMT+00:00" counts as none: Chromium and Node name UTC that way). */
export function word(zone, locale) {
  try {
    const f = new Intl.DateTimeFormat(locale, { timeZone: zone, timeZoneName: 'longGeneric' });
    const name = f.formatToParts(new Date()).find((p) => p.type === 'timeZoneName')?.value;
    return name && !/^GMT([+-]|$)/.test(name) ? name.replace(/ Time$/, ' time') : zone;
  } catch {
    return zone;
  }
}

/** The tour stop's zone on a `YYYY-MM-DD` date, if any. */
export const stopOn = (tour, d) => (tour || []).find((s) => s.from <= d && d <= s.to)?.zone;

/** Mount on `form` after its `[data-tz]` note. Returns `{load(tz, page), date(d), value()}`. */
export function zones(form, note = form.querySelector('[data-tz]')) {
  const input = form.elements.namedItem('zone') ||
    form.appendChild(Object.assign(document.createElement('input'), { type: 'hidden', name: 'zone' }));
  const g = Object.assign(document.createElement('div'), { className: 'li-book-chips li-book-zones', hidden: true });
  g.setAttribute('role', 'radiogroup');
  g.setAttribute('aria-label', 'Time zone of the event');
  if (note) note.after(g); else form.append(g);
  let owner = '', tour = [], byHand = false;
  const set = (z) => {
    input.value = z || '';
    for (const b of g.children) b.setAttribute('aria-checked', String(b.value === z));
    if (note && z) note.textContent = `Times are local to the event (${word(z)}).`;
  };
  const chip = (z) => {
    const b = Object.assign(document.createElement('button'), { type: 'button', className: 'li-book-chip', value: z, textContent: word(z) });
    b.setAttribute('role', 'radio');
    b.addEventListener('click', () => { byHand = true; set(z); });
    return b;
  };
  return {
    load(tz, page = {}) {
      owner = tz || '';
      tour = page.tour || [];
      const all = [...new Set([...(page.zones || [owner]), ...tour.map((s) => s.zone)].filter(Boolean))];
      g.replaceChildren(...all.map(chip));
      g.hidden = all.length < 2;
      set(input.value || owner);
    },
    date(d) { if (!byHand) set(stopOn(tour, d) || owner); },
    value: () => input.value,
  };
}
