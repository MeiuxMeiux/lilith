// Server error codes (W7-05b contract, plugins/tickets Error::code) in plain words.
export const WORDS = {
  empty: 'Please fill in the title and the description.',
  too_long: 'That is too long; please shorten it.',
  bad_text: 'Please remove unusual control characters from the text.',
  bad_kind: 'Please pick bug, question or idea.',
  bad_url: 'The page address could not be used.',
  bad_origin: 'Reports can only point at pages on this site.',
  bad_image: 'Screenshots must be PNG, JPEG or WebP images.',
  too_many_shots: 'At most 3 screenshots, please.',
  too_large: 'A screenshot is too big (4 MB each at most).',
  too_big_pixels: 'That image is too large. Try a smaller screenshot.',
  over_quota: 'Screenshots cannot be stored right now; try without them.',
  slow_down: 'Too many reports in a short time; please wait a minute.',
  bot: 'The form could not be verified; reload the page and try again.',
  csrf: 'Your session changed; reload the page and try again.',
  busy: "We're busy. Try again in a moment.",
  offline: 'Could not reach the site; check your connection.',
};

const BY_STATUS = { 403: 'bot', 413: 'too_large', 429: 'slow_down', 503: 'busy' };

/** A message for a failed reply: its `{error}` code, else the status, else a generic line. */
export function say(status, code) {
  const w = WORDS[code] || WORDS[BY_STATUS[status]];
  return w || `Something went wrong (${code || status}); please try again.`;
}
