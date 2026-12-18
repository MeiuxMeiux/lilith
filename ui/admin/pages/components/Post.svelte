<script>
  // Post fields (kind `post` only): excerpt with a live count, cover from the shared
  // li-media-picker (alt required), tag chips (Enter or Add; paste many; × removes one) and
  // the draft preview link. Save PUTs only the changed fields; the server answers the truth.
  import { previewUrl } from '../src/api.js';
  import { EXCERPT_MAX, addTags, coverFromPick, diff, load, problems, refused, removeTag, store } from '../src/post.js';
  import { why } from '../src/words.js';

  let { api, id } = $props();
  const empty = () => ({ excerpt: '', cover: null, tags: [] });
  let was = $state(empty());
  let p = $state(empty());
  let typed = $state('');
  let tagErr = $state('');
  let bad = $state([]);
  let err = $state('');
  let done = $state('');
  let busy = $state(false);
  let picking = $state(false);

  $effect(() => {
    const at = id;
    err = done = '';
    load(api, at).then(
      (d) => at === id && ((was = d), (p = structuredClone(d))),
      (e) => (err = why(e).text),
    );
  });

  const touch = () => ((done = ''), (bad = []));
  const count = $derived([...p.excerpt.trim()].length);
  function add() {
    const r = addTags(p.tags, typed);
    tagErr = r.error;
    if (!r.error) ((p.tags = r.tags), (typed = ''), touch());
  }
  const keys = (e) => e.key === 'Enter' && (e.preventDefault(), add());
  async function save() {
    bad = problems(p);
    const patch = diff(was, $state.snapshot(p));
    if (bad.length || !Object.keys(patch).length) return void (done = bad.length ? '' : 'Nothing changed.');
    busy = true;
    err = '';
    try {
      was = await store(api, id, patch);
      p = structuredClone($state.snapshot(was));
      done = 'Post details saved.';
    } catch (e) {
      err = refused(e) ?? why(e).text;
    }
    busy = false;
  }
</script>

<section class="stack" aria-labelledby="po-h" data-post>
  <h3 id="po-h">Post details</h3>
  <li-input label="Excerpt" data-field="excerpt" value={p.excerpt} hint={`${count} / ${EXCERPT_MAX}. Empty: the site writes one.`}
    error={count > EXCERPT_MAX ? bad[0] || `Too long by ${count - EXCERPT_MAX}.` : ''}
    oninput={(e) => ((p.excerpt = e.currentTarget.value ?? ''), touch())}></li-input>
  <div class="card stack" data-cover>
    {#if p.cover}
      <div class="item">
        <img class="mini" src={p.cover.src} alt="" />
        <li-input class="grow" label="Cover alt text" data-field="cover-alt" required value={p.cover.alt}
          error={bad.length && !p.cover.alt.trim() ? 'Alt text is required.' : ''}
          oninput={(e) => ((p.cover.alt = e.currentTarget.value ?? ''), touch())}></li-input>
        <li-button variant="secondary" data-act="cover-remove" onclick={() => ((p.cover = null), touch())}>Remove cover</li-button>
      </div>
    {:else}<p class="note" data-cover-empty>No cover image.</p>{/if}
    <li-button variant="secondary" data-act="cover-pick" onclick={() => (picking = true)}>{p.cover ? 'Change cover' : 'Choose cover'}</li-button>
  </div>
  <div class="stack" data-tags>
    <ul class="row rows" aria-label="Tags">
      {#each p.tags as t, i (t)}
        <li class="chip on" data-tag={t}>{t}
          <li-button variant="ghost" data-act="tag-remove" aria-label={`Remove tag ${t}`}
            onclick={() => ((p.tags = removeTag(p.tags, i)), touch())}>×</li-button></li>
      {/each}
    </ul>
    <div class="row">
      <li-input class="grow" label="Add tags" data-field="tag" value={typed} error={tagErr} hint="Comma or Enter between tags."
        oninput={(e) => ((typed = e.currentTarget.value ?? ''), (tagErr = ''))} onkeydown={keys}></li-input>
      <li-button variant="secondary" data-act="tag-add" onclick={add}>Add</li-button>
    </div>
  </div>
  <div class="row">
    <li-button variant="primary" data-act="post-save" disabled={busy} onclick={save}>Save post details</li-button>
    <a class="note" data-preview-link href={previewUrl(id)} target="_blank" rel="noopener">Open draft preview</a>
  </div>
  {#if err}<p class="err" role="alert" data-err="post">{err}</p>{/if}
  <p class="note" role="status" aria-live="polite" data-post-saved>{done}</p>
  <li-media-picker open={picking} {api} onclose={() => (picking = false)}
    onpick={(e) => ((picking = false), (p.cover = coverFromPick(e.detail) ?? p.cover), touch())}></li-media-picker>
</section>
