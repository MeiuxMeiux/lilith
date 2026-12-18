// MediaSession glue for li-player: lock screen, headset and car controls. Every call is
// guarded: the API is missing in some webviews and setActionHandler throws for actions a
// browser does not know. Artwork must be same-origin (CSP img-src 'self').

const ACTIONS = ['play', 'pause', 'previoustrack', 'nexttrack', 'seekbackward', 'seekforward', 'seekto', 'stop'];

const ms = (nav) => (nav && 'mediaSession' in nav ? nav.mediaSession : null);

/** Bind handlers { play, pause, prev, next, seek(to), skip(by), stop }; returns an unbind. */
export function bind(nav, h) {
  const s = ms(nav);
  if (!s) return () => {};
  const map = {
    play: () => h.play(),
    pause: () => h.pause(),
    previoustrack: () => h.prev(),
    nexttrack: () => h.next(),
    seekbackward: (d) => h.skip(-(d?.seekOffset || 10)),
    seekforward: (d) => h.skip(d?.seekOffset || 10),
    seekto: (d) => h.seek(d?.seekTime ?? 0),
    stop: () => h.stop(),
  };
  for (const a of ACTIONS) set(s, a, map[a]);
  return () => ACTIONS.forEach((a) => set(s, a, null));
}

function set(s, action, fn) {
  try {
    s.setActionHandler(action, fn);
  } catch {
    /* action not supported here */
  }
}

export function meta(nav, track) {
  const s = ms(nav);
  if (!s || !track) return;
  const init = { title: track.title, artist: track.artist, album: track.album, artwork: track.art ? [{ src: track.art }] : [] };
  try {
    s.metadata = typeof MediaMetadata === 'function' ? new MediaMetadata(init) : init;
  } catch {
    s.metadata = init;
  }
}

export function state(nav, playing) {
  const s = ms(nav);
  if (s) s.playbackState = playing ? 'playing' : 'paused';
}

export function position(nav, duration, rate, pos) {
  const s = ms(nav);
  if (!s || !Number.isFinite(duration) || duration <= 0) return;
  try {
    s.setPositionState({ duration, playbackRate: rate || 1, position: Math.min(Math.max(0, pos), duration) });
  } catch {
    /* some engines refuse position state mid-load */
  }
}
