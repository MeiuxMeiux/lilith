<svelte:options
  customElement={{
    tag: 'li-player',
    shadow: 'open',
    props: {
      tracks: { type: 'Array' },
      layout: { type: 'String', reflect: true },
      persist: { type: 'String' },
      label: { type: 'String' },
    },
    extend: kit(css),
  }}
/>

<script>
  // li-player (Orpheus): queue, shuffle, repeat (all/one/off), preload of the next track,
  // MediaSession (lock screen, headset, car) and two layouts: `mini` (strip) and `full`
  // (adds the queue list). The queue + position are saved to sessionStorage under `persist`
  // ('' = off), so they survive a full page load; put the element in a persistent shell
  // region and it survives in-app navigation untouched. `el.media` is the <audio> node for a
  // waveform or a Vizeiux hook. Events: track {index, track}, playstate {playing}.
  import * as Q from '../src/player.js';
  import * as S from '../src/session.js';
  import { emit, kit } from '../src/host.js';
  import css from './player.css?inline';
  import './Slider.svelte';

  let { tracks = [], layout = 'mini', persist = 'li-player', label = 'Player' } = $props();
  const me = $host();
  let audio = $state(); let ahead = $state(); let playing = $state(false);
  let time = $state(0); let dur = $state(0);
  let q = $state(Q.create([]));
  let resumeAt = 0; let shown = '';

  const store = () => { try { return persist ? sessionStorage : null; } catch { return null; } };
  const srcs = (list) => list.map((t) => t.src).join('\n');
  const cur = $derived(Q.current(q));
  const nextUp = $derived(Q.upNext(q));

  // Adopt a new `tracks` list unless it is the queue already playing (a restored queue wins
  // over the same list re-rendered by a navigation).
  $effect(() => {
    const fresh = Q.create(tracks);
    if (!shown) {
      const old = Q.restore(store(), persist);
      if (old && (!fresh.tracks.length || srcs(old.tracks) === srcs(fresh.tracks))) {
        q = old;
        resumeAt = old.t;
        shown = srcs(old.tracks);
        return;
      }
    }
    if (fresh.tracks.length && srcs(fresh.tracks) !== shown) {
      q = fresh;
      shown = srcs(fresh.tracks);
    }
  });

  $effect(() => {
    if (!audio || !cur) return;
    if (audio.getAttribute('src') !== cur.src) audio.setAttribute('src', cur.src);
    S.meta(navigator, cur);
    emit(me, 'track', { index: Q.index(q), track: cur });
  });
  $effect(() => {
    if (ahead) nextUp && nextUp.src !== cur?.src ? ahead.setAttribute('src', nextUp.src) : ahead.removeAttribute('src');
  });
  $effect(() => Q.save(q, store(), persist));
  $effect(() => S.bind(navigator, { play, pause, prev, next, stop, seek, skip: (by) => seek(audio.currentTime + by) }));
  $effect(() => {
    Object.defineProperty(me, 'media', { get: () => audio, configurable: true });
    const keep = () => Q.save({ ...q, t: audio?.currentTime || 0 }, store(), persist);
    addEventListener('pagehide', keep);
    return () => removeEventListener('pagehide', keep);
  });

  // An autoplay refusal leaves the player paused, with no error surface.
  const play = () => cur && audio.play?.()?.catch?.(() => (playing = false));
  const pause = () => audio.pause?.();
  const toggle = () => (audio.paused ? play() : pause());
  function go(nq, start) {
    q = nq;
    audio.setAttribute('src', Q.current(nq)?.src ?? '');
    audio.currentTime = 0;
    if (start) play();
  }
  const next = () => go(Q.next(q), playing);
  function prev() {
    if ((audio.currentTime || 0) > 3) return void (audio.currentTime = 0);
    go(Q.prev(q, 0), playing);
  }
  const stop = () => (pause(), (audio.currentTime = 0));
  const seek = (to) => dur > 0 && (audio.currentTime = Math.min(Math.max(0, to), dur));
  const pick = (i) => go(Q.jump(q, i), true);
  const onended = () => ((r) => go(r.q, r.play))(Q.ended(q));
  function onplay() { playing = true; S.state(navigator, true); emit(me, 'playstate', { playing: true }); }
  function onpause() { playing = false; S.state(navigator, false); emit(me, 'playstate', { playing: false }); }
  function onmeta() {
    dur = audio.duration || 0;
    if (resumeAt > 0 && resumeAt < dur) audio.currentTime = resumeAt;
    resumeAt = 0;
  }
  function ontime() {
    time = audio.currentTime || 0;
    if (Math.floor(time) % 5 === 0) S.position(navigator, dur, audio.playbackRate, time);
  }
  function onerror() { if (q.tracks.length > 1 && Q.upNext(q)) go(Q.next(q), playing); }
</script>

<section class="player" aria-label={label} part="player">
  <audio bind:this={audio} preload="metadata" {onended} {onplay} {onpause} onloadedmetadata={onmeta} ontimeupdate={ontime} {onerror}></audio>
  <audio bind:this={ahead} preload="auto" class="ahead" aria-hidden="true"></audio>
  <div class="now">
    <span class="title" data-now>{cur?.title || 'Nothing queued'}</span>
    {#if cur?.artist}<span class="artist">{cur.artist}</span>{/if}
  </div>
  <div class="controls">
    <button type="button" data-act="shuffle" aria-label="Shuffle" aria-pressed={q.shuffle} onclick={() => (q = Q.toggleShuffle(q))} disabled={!cur}>
      <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 7h3l10 10h3M4 17h3l3-3m4-4 3-3h3M17 4l3 3-3 3M17 14l3 3-3 3" /></svg>
    </button>
    <button type="button" data-act="prev" aria-label="Previous" onclick={prev} disabled={!cur}>
      <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M6 5v14M19 5 9 12l10 7z" /></svg>
    </button>
    <button type="button" data-act="play" data-focus class="main" aria-label={playing ? 'Pause' : 'Play'} onclick={toggle} disabled={!cur}>
      {#if playing}<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M8 5v14M16 5v14" /></svg>
      {:else}<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M7 4v16l13-8z" /></svg>{/if}
    </button>
    <button type="button" data-act="next" aria-label="Next" onclick={next} disabled={!cur}>
      <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M18 5v14M5 5l10 7-10 7z" /></svg>
    </button>
    <button type="button" data-act="repeat" aria-label={`Repeat: ${q.repeat}`} aria-pressed={q.repeat !== 'off'} onclick={() => (q = Q.cycleRepeat(q))} disabled={!cur}>
      <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 11V8h14l-3-3M20 13v3H6l3 3" /></svg>
      {#if q.repeat === 'one'}<span class="one">1</span>{/if}
    </button>
  </div>
  <div class="seek">
    <span class="time">{Q.fmt(time)}</span>
    <li-slider label="" min={0} max={Math.max(1, Math.floor(dur))} value={Math.floor(time)} valuetext={`${Q.fmt(time)} of ${Q.fmt(dur)}`} disabled={!cur} onchange={(e) => seek(e.detail.value)}></li-slider>
    <span class="time">{Q.fmt(dur)}</span>
  </div>
  {#if layout === 'full' && q.tracks.length}
    <ol class="queue" part="queue" aria-label="Queue">
      {#each q.tracks as t, i (i)}
        <li><button type="button" class="row" data-i={i} aria-current={i === Q.index(q) ? 'true' : undefined} onclick={() => pick(i)}>
          <span class="t">{t.title || t.src}</span>{#if t.artist}<span class="a">{t.artist}</span>{/if}
        </button></li>
      {/each}
    </ol>
  {/if}
</section>
