<svelte:options
  customElement={{
    tag: 'li-admin-shell',
    shadow: 'open',
    props: { navUrl: { type: 'String', attribute: 'nav-url' }, csrf: { type: 'String' } },
    extend: kit(css),
  }}
/>

<script>
  // li-admin-shell: header + nav + breadcrumbs + one panel. Nav JSON is fetched at runtime (`refresh()`, on focus and
  // `li-nav-changed`) into the registry (src/nav.js model); the server filters by live RBAC, the shell never re-filters.
  // W3-05b: the rail shows one space (src/spaces.js); li-admin-spaces (only when `rail`) switches and re-pins the
  // landing space; nav 403 = no-access state; personal panels (Account) are header icon buttons (label = sr text at
  // <= 640 px, where spaces + Feedback move into the drawer, DD-42). Rail state is per user
  // (src/rail.js); Ctrl/Cmd+K = palette (src/palette.js; q >= 2 chars adds a Search group, src/search.js). `api` is the CSRF client panels use; a step-up 401 opens
  // li-step-up (on <body>) and retries once. Walkthrough: `[data-walkthrough]`, `walkthrough(point)`, a `walkthrough`
  // event per panel. Mode: from the path (auth.js modeFor), 'signin' after a sign_in ApiError or a link/recover passkey.
  import { kit } from '../../../kit/src/host.js'; import { ApiError } from '../src/api.js';
  import { home, modeFor } from '../src/auth.js'; import { session } from '../src/session.js';
  import { fromHash, model, toHash } from '../src/nav.js'; import { entry, inSpace, spaceOf } from '../src/spaces.js';
  import { flat, tree } from '../src/registry.js'; import { iconFor, paths } from '../src/icons.js'; import { poller, withCounts } from '../src/badges.js'; import { actions, commands, found, parse } from '../src/palette.js'; import { IDLE, searcher } from '../src/search.js';
  import { crumbs, defaults, load, remember, resolve, save, storageKey, toggle } from '../src/rail.js';
  import css from './shell.css?inline';
  import './Nav.svelte'; import './PanelHost.svelte'; import './StepUp.svelte'; import './Spaces.svelte'; import './SignIn.svelte'; import './Setup.svelte'; import './Redeem.svelte'; import { load as chunk } from '../src/panels.js';

  let { navUrl = '/admin/api/nav', csrf = '' } = $props();
  const me = $host();
  const NARROW = '(max-width: 640px)';
  let token = csrf || document.querySelector('meta[name="csrf-token"]')?.getAttribute('content') || '';
  let nav = $state({ entries: [], spaces: [], landing: '', rail: false, user: '', product: '' });
  let ui = $state(defaults()), key = '';
  let current = $state(fromHash(location.hash));
  let loaded = $state(false), navErr = $state(''), alert = $state(''), denied = $state(false), space = $state('');
  let narrow = $state(false), menu = $state(false), palette = $state(), after = '', mode = $state(modeFor(location.pathname));
  let counts = $state({}); const groups = $derived(tree(inSpace(withCounts(nav.entries, counts), space)));
  const list = $derived(flat(nav.entries));
  const active = $derived(list.find((p) => p.id === current) ?? list.find((p) => p.id === entry(nav.entries, nav.spaces, space)) ?? null);
  const personal = $derived(nav.entries.filter((e) => e.personal));
  const cmds = $derived(commands(list, ui, active?.id)), feedback = $derived(list.some((p) => p.tag === 'li-tickets')); $effect(() => { if (feedback) chunk('li-admin-feedback').catch(() => {}); });
  let sr = $state(IDLE); const find = searcher((s) => (sr = s)), hits = $derived(found(sr));
  const { api, prompt } = session(() => token, (t) => (token = t), (e) => {
    if (e instanceof ApiError && e.kind === 'sign_in') mode = mode === 'app' ? 'signin' : mode;
    else if (e instanceof ApiError && e.kind !== 'http') alert = e.message;
  });
  const live = poller(api.get, (c) => (counts = c));
  me.api = api; me.walkthrough = (point) => me.shadowRoot.querySelector(`[data-walkthrough="${CSS.escape(point)}"]`);

  me.refresh = async () => {
    if (mode !== 'app') return;
    try {
      nav = model(await api.get(navUrl)), live.run(nav.entries);
      if (key !== storageKey(nav.user)) (key = storageKey(nav.user)), (ui = load(key));
      if (!nav.spaces.some((x) => x.id === space)) space = spaceOf(nav.entries, current) || nav.landing;
      (navErr = ''), (denied = false);
    } catch (e) {
      if (e?.status === 403) (denied = true), (navErr = ''), (nav = model(null));
      else navErr = e?.message || 'The navigation could not be loaded.';
    }
    loaded = true;
  };

  const set = (patch) => ((ui = { ...ui, ...patch }), save(key || storageKey(''), ui));
  function go(id) {
    (current = id), (menu = false), (space = spaceOf(nav.entries, id) || space), set({ recents: remember(ui.recents, id) });
    if (location.hash !== toHash(id)) history.replaceState(null, '', toHash(id));
  }
  const enter = (id) => ((space = id), entry(nav.entries, nav.spaces, id) && go(entry(nav.entries, nav.spaces, id)));
  const pin = (id) => api.put('/admin/api/nav/landing', { space: id }).then(() => me.refresh(), (e) => (alert = e?.message || 'Not saved.'));

  $effect(() => {
    document.body.append(prompt);
    const mq = matchMedia(NARROW);
    const onmq = () => ((narrow = mq.matches), narrow || (menu = false));
    onmq();
    mq.addEventListener('change', onmq);
    const onfocus = () => me.refresh();
    const on = [[window, 'hashchange', () => fromHash(location.hash) && go(fromHash(location.hash))], [window, 'focus', onfocus], [document, 'li-nav-changed', onfocus]];
    on.forEach(([t, n, f]) => t.addEventListener(n, f));
    me.refresh();
    return () => (live.stop(), prompt.remove(), mq.removeEventListener('change', onmq), on.forEach(([t, n, f]) => t.removeEventListener(n, f)));
  });

  $effect(() => void (active && me.dispatchEvent(new CustomEvent('walkthrough', { bubbles: true, composed: true, detail: { point: 'panel', id: active.id } }))));

  async function authed(e) {
    if (e.detail?.csrf) token = e.detail.csrf;
    if (mode === 'setup' || mode === 'invite') history.replaceState(null, '', home(location.pathname));
    const next = e.detail?.next || after;
    (alert = navErr = after = ''), (mode = 'app');
    await me.refresh();
    if (next) go(next);
  }
  // BETA-E2E-01b: the header's Sign out posts the real route (CSRF via `api`), then shows sign-in; nav is dropped.
  const signOut = () => api.post('/admin/api/auth/sign-out', {}).then(() => ((token = ''), (nav = { ...model(null), product: nav.product }), (current = ''), (mode = 'signin')), (e) => (alert = e?.message || 'Sign out failed. Try again.'));
  const added = (e) => (history.replaceState(null, '', home(location.pathname)), (after = e.detail?.next ?? ''), (mode = 'signin'));

  const ACTIONS = actions(go, set, () => ui, () => me.refresh());
  const oncommand = (e) => { const [k, arg] = parse(e.detail.value); ACTIONS[k]?.(arg); };
</script>

{#if mode === 'setup' || mode === 'hearth'}
  {#if mode === 'setup'}<li-admin-setup ondone={authed}></li-admin-setup>{:else}<li-admin-panel tag="li-admin-hearth" label="Set up" {api}></li-admin-panel>{/if}
{:else if mode === 'link' || mode === 'recover' || mode === 'invite'}
  <li-admin-redeem kind={mode} ondone={mode === 'invite' ? authed : added}></li-admin-redeem>
{:else if mode === 'signin' || mode === 'handoff'}
  <li-admin-sign-in kind={mode} product={nav.product} ondone={authed}></li-admin-sign-in>
{:else}
<div class="shell" data-narrow={narrow ? '' : undefined} data-rail={ui.collapsed && !narrow ? '' : undefined}>
  {#snippet ico(name, label)}<svg class="glyph" viewBox="0 0 24 24" aria-hidden="true" focusable="false">{#each paths(name) as d, i (i)}<path {d} />{/each}</svg><span class="txt">{label}</span>{/snippet}
  {#snippet tools()}{#if nav.rail}<li-admin-spaces spaces={nav.spaces} current={space} landing={nav.landing} onspace={(e) => enter(e.detail.id)} onspacepin={(e) => pin(e.detail.id)}></li-admin-spaces>{/if}{#if feedback}<li-admin-feedback data-walkthrough="feedback"></li-admin-feedback>{/if}{/snippet}
  <header class="top" data-walkthrough="header">
    {#if narrow}<li-button class="ico" variant="secondary" pressed={menu} data-walkthrough="menu" onclick={() => (menu = !menu)}>{@render ico('menu', 'Menu')}</li-button>{/if}
    <span class="product">{nav.product || 'Admin'}</span>
    {#if !narrow}{@render tools()}{/if}
    {#each personal as p (p.id)}<li-button class="ico" variant="secondary" data-personal={p.id} pressed={active?.id === p.id} onclick={() => go(p.id)}>{@render ico(iconFor(p) || 'user', p.label)}</li-button>{/each}
    <li-button class="ico" variant="secondary" data-walkthrough="palette" onclick={() => (palette.open = true)}>{@render ico('search', 'Commands')}<kbd>Ctrl K</kbd></li-button>
    <li-button class="ico" variant="secondary" data-walkthrough="sign-out" onclick={signOut}>{@render ico('exit', 'Sign out')}</li-button>
  </header>
  <aside id="side" class="side" hidden={narrow && !menu}>
    {#if narrow}<div class="tools">{@render tools()}</div>{/if}
    <li-admin-nav tree={groups} pins={resolve(ui.pins, list)} closed={ui.closed} current={active?.id ?? ''} collapsed={ui.collapsed && !narrow} fixed={narrow}
      density={narrow ? 'comfortable' : ui.density} onnavigate={(e) => go(e.detail.id)} onnavtoggle={(e) => set({ closed: toggle(ui.closed, e.detail.key) })}
      onnavrail={ACTIONS.rail} onnavdensity={(e) => set({ density: e.detail.value })}></li-admin-nav>
  </aside>
  <main class="main" data-walkthrough="main">
    <p class="alert" role="alert">{alert}</p>
    {#if active}<nav class="crumbs" aria-label="Breadcrumb"><ol>{#each crumbs(active) as c, i (i)}<li aria-current={i === crumbs(active).length - 1 ? 'page' : undefined}>{c}</li>{/each}</ol></nav>{/if}
    <svelte:boundary onerror={(e) => (alert = e?.message || 'Something went wrong.')}>
      {#if navErr}
        <div class="state" role="alert"><h1>Navigation unavailable</h1><p>{navErr}</p>
          <li-button variant="secondary" onclick={() => me.refresh()}>Retry</li-button></div>
      {:else if denied}
        <div class="state" role="alert" data-denied><h1>No admin access</h1><p>Your account has no admin area. Ask an owner to give you a role.</p></div>
      {:else if active}
        <li-admin-panel tag={active.tag} label={active.label} {api}></li-admin-panel>
      {:else if loaded}
        <div class="state" role="status"><h1>Nothing to manage yet</h1><p>Enable a plugin and its panel appears here, no rebuild needed.</p></div>
      {/if}
      {#snippet failed(_e, reset)}
        <div class="state" role="alert"><h1>The admin hit an error</h1><li-button onclick={reset}>Try again</li-button></div>
      {/snippet}
    </svelte:boundary>
  </main>
  <li-command-palette bind:this={palette} label="Admin commands" {oncommand} onquery={(e) => find.query(e.detail.q)} onclose={find.stop}>
    {#each cmds as c (c.value)}<li-command value={c.value} hint={c.hint} keywords={c.keywords}>{c.text}</li-command>{/each}
    {#each hits as h, i (i)}<li-command value={h.value} group="Search" detail={h.snippet}>{h.title}</li-command>{/each}
  </li-command-palette>
</div>
{/if}
