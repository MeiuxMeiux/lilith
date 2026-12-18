// Tour stops (DS-109/110): settings keep `requests.tour` as "a..b=Zone, c=Zone" and
// `requests.zones` as "Zone,Zone". A stop's zone is the default for requests on its
// dates; the choices are the owner tz plus the offered zones (and any zone already used).
const ISO = /^\d{4}-\d{2}-\d{2}$/;

/** True for a zone name Intl knows. */
export function known(zone) {
  try {
    return !!zone && !!new Intl.DateTimeFormat('en-US', { timeZone: zone });
  } catch {
    return false;
  }
}

/** Tour text -> sorted [{from, to, zone}] (bad stops dropped). */
export function stops(text) {
  return String(text ?? '').split(',').map((p) => p.trim()).filter(Boolean).map((p) => {
    const [d, zone = ''] = p.split('=').map((x) => x.trim());
    const [from, to = from] = d.split('..').map((x) => x.trim());
    return { from, to, zone };
  }).filter((s) => ISO.test(s.from) && ISO.test(s.to) && s.from <= s.to && known(s.zone))
    .sort((x, y) => x.from.localeCompare(y.from));
}

export const stopText = (ss) => ss.map((s) => `${s.from === s.to ? s.from : `${s.from}..${s.to}`}=${s.zone}`).join(', ');

/** The zone choices: owner tz first, then offered zones, then zones the stops use. */
export function choices(tz, zones, ss = []) {
  const offered = String(zones ?? '').split(',').map((z) => z.trim());
  return [...new Set([tz, ...offered, ...ss.map((s) => s.zone)].filter(known))];
}

/** "Mountain time" for a zone (the IANA name when Intl has no generic name). */
export function zoneWord(zone) {
  try {
    const f = new Intl.DateTimeFormat('en-US', { timeZone: zone, timeZoneName: 'longGeneric' });
    const name = f.formatToParts(0).find((x) => x.type === 'timeZoneName')?.value;
    return name ? name.replace(/ Time$/, ' time') : zone;
  } catch {
    return zone;
  }
}
