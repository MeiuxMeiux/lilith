use super::*;

#[test]
fn debug_is_the_marker_and_scrub_replaces_every_echo() {
    let s = SecretHeader::new("X-Api-Token", "notes_api_token", "nocturne-fake-77");
    let d = format!("{s:?}");
    assert_eq!(d, r#"("x-api-token", "lilith-secret-ref:notes_api_token")"#);
    let body = b"a nocturne-fake-77 b nocturne-fake-77";
    let got = String::from_utf8(scrub(body, &[s])).unwrap();
    let m = "lilith-secret-ref:notes_api_token";
    assert_eq!(got, format!("a {m} b {m}"));
}

#[test]
fn bearer_wire_value_debug_and_scrub_keep_the_ref_form() {
    let s = SecretHeader::bearer("Authorization", "or_key", "nocturne-fake-88");
    assert_eq!(s.expose(), "Bearer nocturne-fake-88");
    let m = "Bearer lilith-secret-ref:or_key";
    assert_eq!(s.marker(), m);
    assert_eq!(format!("{s:?}"), format!("(\"authorization\", {m:?})"));
    let body = b"got Bearer nocturne-fake-88; bare nocturne-fake-88";
    let got = String::from_utf8(scrub(body, &[s])).unwrap();
    assert_eq!(got, format!("got {m}; bare lilith-secret-ref:or_key"));
}

#[test]
fn only_the_two_exact_forms_are_refs() {
    use RefForm::*;
    let cases = [
        ("application/json", Plain),
        ("Bearer plain-token", Plain),
        ("lilith-secret-ref:a.b", Whole("a.b")),
        ("Bearer lilith-secret-ref:a.b", Bearer("a.b")),
        ("Basic lilith-secret-ref:x", Malformed),
        ("bearer lilith-secret-ref:x", Malformed),
        ("Bearer  lilith-secret-ref:x", Malformed),
        ("Bearer\tlilith-secret-ref:x", Malformed),
        (" Bearer lilith-secret-ref:x", Malformed),
        ("xBearer lilith-secret-ref:x", Malformed),
        ("Bearer lilith-secret-ref:x trailing", Malformed),
        ("Bearer lilith-secret-ref:x\r\nX-Evil: 1", Malformed),
        ("lilith-secret-ref:", Malformed),
        ("Bearer lilith-secret-ref:", Malformed),
        ("token=lilith-secret-ref:x", Malformed),
        ("lilith-secret-ref:{name}", Malformed),
    ];
    for (v, want) in cases {
        assert_eq!(parse_ref(v), want, "{v:?}");
    }
}
