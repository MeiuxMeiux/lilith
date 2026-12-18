// Font upload: validate the form, then POST multipart to the admin API. Every upload needs
// a licence note; conversion to woff2 and subsetting happen on the server, never here.
import { checkFont } from './sniff.js';

export const ENDPOINT = '/admin/api/fonts';
export const LICENCES = [
  ['OFL-1.1', 'SIL Open Font License 1.1'],
  ['other', 'Other licence (paste its text)'],
];
const FAMILY = /^[A-Za-z0-9][A-Za-z0-9 -]{0,63}$/;

/** {family, licence, licenceText} -> {field: message}; empty when the fields are fine. */
export function metaErrors({ family = '', licence = '', licenceText = '' } = {}) {
  const e = {};
  if (!FAMILY.test(family.trim())) e.family = 'Give the family a name: letters, digits, spaces and dashes, up to 64.';
  if (!LICENCES.some(([k]) => k === licence)) e.licence = 'Choose the licence the font is released under.';
  if (!licenceText.trim()) e.licenceText = 'Paste the licence text or a note on where it permits use. It is required.';
  return e;
}

/** Validate everything, then POST through the injected admin client (`api.request`; the
 *  shell's client answers a 401 StepUp with li-step-up and retries once). A 507 quota comes
 *  back as a form error, never a throw. */
export async function upload(api, file, meta) {
  const errors = metaErrors(meta);
  const check = await checkFont(file);
  if (check.error) errors.file = check.error;
  if (Object.keys(errors).length) return { errors };
  if (!api?.request) return { errors: { form: 'The admin API is not connected, so nothing was uploaded.' } };
  const body = new FormData();
  body.append('family', meta.family.trim());
  body.append('licence', meta.licence);
  body.append('licence_text', meta.licenceText.trim());
  body.append('kind', check.kind);
  body.append('file', file, file.name);
  let res;
  try {
    res = await api.request(ENDPOINT, { method: 'POST', body });
  } catch (e) {
    if (e?.status === 507 && e.body?.error === 'font_quota') return { errors: { form: quotaMessage(e.body) } };
    throw e; // step-up cancel, CSRF, network: the client's own plain-language message
  }
  return { ok: true, result: res.status === 204 ? null : await res.json() };
}

const mib = (n) => `${(Number(n) / 1024 / 1024).toFixed(1).replace(/\.0$/, '')} MiB`;

/** 507 {font_quota, used, quota} -> the sentence the panel announces. */
export function quotaMessage({ used = 0, quota = 0 } = {}) {
  return `The font storage quota is full (${mib(used)} of ${mib(quota)} used), so nothing was uploaded.`;
}
