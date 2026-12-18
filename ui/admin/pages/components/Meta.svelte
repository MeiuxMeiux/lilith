<script>
  // Title + slug form, two modes. create: a new draft page (or post, the switch adds kind
  // 'post') at the top level or inside the selected page (POST {parent, slug, title, kind?}). rename: the selected page's title/slug (PUT
  // meta, only changed fields). The slug is checked here first (no / or spaces); a server
  // refusal (409 slug_taken, 422 bad_slug | bad_title) is still shown beside its field.
  import { untrack } from 'svelte';
  import { create, meta } from '../src/api.js';
  import { fieldOf, slugProblem, why } from '../src/words.js';

  let { api, mode = 'create', page = null, under = null, busy = false, ondone } = $props();
  // Seeded once: the rename form is re-created per page ({#key page.id} in the panel).
  const seed = (k) => untrack(() => (mode === 'rename' ? page[k] : ''));
  let title = $state(seed('title'));
  let slug = $state(seed('slug'));
  let inside = $state(false);
  let post = $state(false);
  let errs = $state({ title: '', slug: '', general: '' });
  let working = $state(false);
  const v = (e) => e.currentTarget.value ?? '';

  async function submit() {
    errs = { title: title.trim() ? '' : 'A title is required.', slug: slugProblem(slug), general: '' };
    if (errs.title || errs.slug) return;
    working = true;
    try {
      if (mode === 'create') {
        const parent = inside && under ? under.id : '';
        ondone(await create(api, parent, slug, title.trim(), post ? 'post' : 'page'), parent);
        [title, slug, inside, post] = ['', '', false, false];
      } else {
        const patch = {};
        if (title.trim() !== page.title) patch.title = title.trim();
        if (slug !== page.slug) patch.slug = slug;
        if (!Object.keys(patch).length) return void (errs.general = 'Nothing changed.');
        ondone(await meta(api, page.id, patch));
      }
    } catch (e) {
      const at = fieldOf(e) || 'general';
      errs = { ...errs, [at]: why(e).text };
    } finally {
      working = false;
    }
  }
</script>

<section class="stack" aria-labelledby={`${mode}-h`} data-meta={mode}>
  <h3 id={`${mode}-h`}>{mode === 'create' ? 'New page or post' : 'Title and address'}</h3>
  <li-input label="Title" data-field="title" required value={title} error={errs.title}
    oninput={(e) => ((title = v(e)), (errs.title = ''))}></li-input>
  <li-input label="Slug" data-field="slug" required value={slug} error={errs.slug}
    hint="One part of the address: letters, numbers, - and _ (no / or spaces)."
    oninput={(e) => ((slug = v(e)), (errs.slug = slug ? slugProblem(slug) : ''))}></li-input>
  {#if mode === 'create'}
    <li-switch label="It's a post (an update with a date, excerpt, cover and tags)" data-field="post"
      checked={post} onchange={(e) => (post = !!e.detail.checked)}></li-switch>
  {/if}
  {#if mode === 'create' && under}
    <li-switch label={`Inside ${under.title || under.slug}`} data-field="inside" checked={inside}
      onchange={(e) => (inside = !!e.detail.checked)}></li-switch>
  {/if}
  <div class="row">
    <li-button variant="primary" data-act={mode} disabled={busy || working} onclick={submit}
      >{mode === 'create' ? `Create draft ${post ? 'post' : 'page'}` : 'Save title and slug'}</li-button>
  </div>
  {#if errs.general}<p class="err" role="alert" data-err="meta">{errs.general}</p>{/if}
</section>
