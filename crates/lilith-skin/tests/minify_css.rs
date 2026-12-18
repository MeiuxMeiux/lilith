//! DS-99: the served base sheet is minified (comments + whitespace only, no visible change).
use lilith_skin::render::{base_css, minify_css, BASE_CSS};

#[test]
fn comments_and_whitespace_go_strings_and_combinators_stay() {
    let css = "/* top */\n.a  .b > .c {\n  margin: 0 auto;\n  content: \"/* x */  y\";\n}\n\
               @media (scripting: none) and (min-width: 30rem) { .d { color: red; } }\n";
    assert_eq!(
        minify_css(css),
        ".a .b>.c{margin:0 auto;content:\"/* x */  y\"}\
         @media (scripting:none) and (min-width:30rem){.d{color:red}}"
    );
}

#[test]
fn calc_and_pseudo_spaces_are_kept() {
    assert_eq!(
        minify_css(".a :is(.b) { width: calc(1rem + 2px); }"),
        ".a :is(.b){width:calc(1rem + 2px)}"
    );
    assert_eq!(
        minify_css("a::after{content:'a  b'}"),
        "a::after{content:'a  b'}"
    );
}

#[test]
fn base_sheet_is_served_minified_with_every_rule() {
    let min = base_css();
    assert!(
        min.len() + 2500 < BASE_CSS.len(),
        "{} vs {}",
        min.len(),
        BASE_CSS.len()
    );
    assert!(!min.contains("/*"));
    assert_eq!(min.matches('{').count(), BASE_CSS.matches('{').count());
    // DS-100: build.rs output is byte-for-byte the runtime minifier's (same served bytes).
    assert_eq!(min, minify_css(BASE_CSS));
}
