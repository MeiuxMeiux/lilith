// Click-to-load embed (DS-05): the server sends only a facade (our tile + a real button,
// data-provider/data-media). Nothing third-party loads until the visitor presses it; then
// the player URL is built here (mirrors embed_providers::player, checked against shared
// vectors) and the iframe takes the button's place with focus. No motion is added.
const enc = (m) => encodeURIComponent(m);
const MEDIA = /^(?:[A-Za-z0-9_-]{1,100}|(?:album|track)=\d+)(?:\/(?:[A-Za-z0-9_-]{1,100}|(?:album|track)=\d+)){0,3}$/;

export const PLAYERS = {
  soundcloud: (m) => 'https://w.soundcloud.com/player/?url=https%3A%2F%2Fsoundcloud.com%2F' +
    `${enc(m)}&auto_play=true&show_artwork=true&visual=true&sharing=false&download=false&buying=false`,
  youtube: (m) => `https://www.youtube-nocookie.com/embed/${m}?autoplay=1`,
  mixcloud: (m) => `https://player-widget.mixcloud.com/widget/iframe/?autoplay=1&feed=%2F${enc(m)}%2F`,
  spotify: (m) => `https://open.spotify.com/embed/${m}`,
  bandcamp: (m) => `https://bandcamp.com/EmbeddedPlayer/${m}/size=large/tracklist=false/transparent=true/`,
};

/** The player URL for a facade's provider + media, or null when either is not ours. */
export function player(provider, media) {
  const build = Object.hasOwn(PLAYERS, provider) && PLAYERS[provider];
  return build && MEDIA.test(media ?? '') ? build(media) : null;
}

export default function embed(el) {
  const btn = el.querySelector('button.li-facade-play');
  const src = player(el.dataset.provider, el.dataset.media);
  if (!btn || !src) return;
  btn.addEventListener('click', () => {
    const f = document.createElement('iframe');
    f.src = src;
    f.title = btn.getAttribute('aria-label') || 'Player';
    f.allow = 'autoplay; encrypted-media; fullscreen; picture-in-picture';
    f.referrerPolicy = 'strict-origin-when-cross-origin';
    f.loading = 'eager';
    f.tabIndex = 0;
    btn.replaceWith(f);
    el.setAttribute('data-playing', '');
    f.focus({ preventScroll: true });
  }, { once: true });
}
