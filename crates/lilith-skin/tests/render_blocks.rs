//! Golden HTML for the rich block variants (exact, deterministic). Layout: render_layout.rs.
use lilith_skin::render::{Block, Img, Mark, RenderOpts, Span};

fn opts() -> RenderOpts {
    RenderOpts {
        embed_hosts: vec!["video.nocturne.test".into()],
    }
}
fn golden(b: Block, want: &str) {
    assert_eq!(b.html_with(&opts()), want);
    assert_eq!(b.html_with(&opts()), b.html_with(&opts()));
}
fn span(t: &str, marks: Vec<Mark>) -> Span {
    Span {
        text: t.into(),
        marks,
    }
}
fn href(h: &str) -> Mark {
    Mark::Link { href: h.into() }
}

#[test]
fn rich_text_marks_nest_in_fixed_order() {
    let all = vec![
        Mark::Code,
        href("/a"),
        Mark::Bold,
        Mark::Strike,
        Mark::Italic,
        Mark::Underline,
        Mark::Bold,
    ];
    golden(
        Block::RichText {
            spans: vec![span("Night ", vec![]), span("<falls>", all), span("x", vec![href("javascript:x")])],
        },
        "<p>Night <a href=\"/a\" rel=\"nofollow ugc\"><strong><em><u><s><code>&lt;falls&gt;</code></s></u></em></strong></a>x</p>",
    );
}

#[test]
fn code_escapes_and_filters_lang() {
    let code = |lang: &str| Block::Code {
        lang: lang.into(),
        text: "if a < b && c > \"d\" {}".into(),
    };
    golden(
        code("Rust"),
        "<pre class=\"li-code\" data-lang=\"rust\"><code>if a &lt; b &amp;&amp; c &gt; &quot;d&quot; {}</code></pre>",
    );
    golden(
        code("x\" onload=\"y"),
        "<pre class=\"li-code\"><code>if a &lt; b &amp;&amp; c &gt; &quot;d&quot; {}</code></pre>",
    );
}

#[test]
fn embed_frames_only_allowlisted_hosts_and_typed_ids() {
    let e = |host: &str, id: &str| Block::Embed {
        host: host.into(),
        id: id.into(),
        title: "Trailer \"1\"".into(),
    };
    golden(
        e("video.nocturne.test", "abc_D-9"),
        "<iframe class=\"li-embed\" src=\"https://video.nocturne.test/embed/abc_D-9\" title=\"Trailer &quot;1&quot;\" loading=\"lazy\" sandbox=\"allow-scripts allow-same-origin allow-presentation\" referrerpolicy=\"no-referrer\" allow=\"fullscreen\"></iframe>",
    );
    let fallback = "<p class=\"li-embed\">Trailer &quot;1&quot;</p>";
    for (h, id) in [
        ("evil.test", "a"),
        ("video.nocturne.test", "../x"),
        ("video.nocturne.test", "a/b"),
        ("video.nocturne.test", ""),
        ("video.nocturne.test@evil.test", "a"),
        ("VIDEO.nocturne.test", "a"),
    ] {
        golden(e(h, id), fallback);
    }
    // No hosts configured (plain `html()`): never a frame.
    assert_eq!(e("video.nocturne.test", "a").html(), fallback);
}

#[test]
fn gallery_drops_unsafe_images() {
    let i = |s: &str, a: &str| Img {
        src: s.into(),
        alt: a.into(),
    };
    golden(
        Block::Gallery {
            images: vec![i("/m/a.webp", "A"), i("//evil.test/x.png", "B"), i("/m/c.webp", "\"C\"")],
        },
        "<div class=\"li-gallery\"><img src=\"/m/a.webp\" alt=\"A\" loading=\"lazy\"><img src=\"/m/c.webp\" alt=\"&quot;C&quot;\" loading=\"lazy\"></div>",
    );
}
