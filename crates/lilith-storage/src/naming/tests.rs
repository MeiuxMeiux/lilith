use super::*;

#[test]
fn rule_table_names_the_failed_rule() {
    let long = "a".repeat(64);
    let cases: &[(&str, Option<Rule>)] = &[
        ("nocturne-media", None),
        ("nocturne-dl", None),
        ("abc", None),
        (&long[..63], None),
        ("ab", Some(Rule::Length)),
        ("", Some(Rule::Length)),
        (&long, Some(Rule::Length)),
        ("192.168.0.1", Some(Rule::IpShape)),
        ("nocturne.media", Some(Rule::Dots)),
        ("Nocturne-media", Some(Rule::Charset)),
        ("nocturne_media", Some(Rule::Charset)),
        ("noc turne", Some(Rule::Charset)),
        ("nocturné-dl", Some(Rule::Charset)),
        ("-nocturne", Some(Rule::LeadingDash)),
        ("nocturne-", Some(Rule::TrailingDash)),
        ("xn--nocturne", Some(Rule::DoubleDash)),
    ];
    for (name, want) in cases {
        let got = validate_bucket(name);
        match want {
            None => assert_eq!(got, Ok(()), "{name:?}"),
            Some(rule) => assert_eq!(
                got,
                Err(NamingError::Invalid {
                    name: (*name).to_owned(),
                    rule: *rule
                }),
                "{name:?}"
            ),
        }
    }
}

#[test]
fn product_is_lowercased_but_never_rewritten() {
    assert_eq!(product_slug("Nocturne").unwrap(), "nocturne");
    assert_eq!(product_slug("ab").unwrap(), "ab");
    let bad = |p: &str| match product_slug(p) {
        Err(NamingError::Invalid { rule, .. }) => rule,
        other => panic!("{p:?}: {other:?}"),
    };
    assert_eq!(bad("Noc Turne"), Rule::Charset);
    assert_eq!(bad("noc.turne"), Rule::Dots);
    assert_eq!(bad(""), Rule::Length);
    // 56 chars + "-backups" = 64: the derived name fails, not silently truncated.
    let p = "n".repeat(56);
    assert_eq!(
        plan(&p).unwrap_err(),
        NamingError::Invalid {
            name: format!("{p}-backups"),
            rule: Rule::Length
        }
    );
}

#[test]
fn plan_derives_four_buckets_in_order() {
    let p = plan("Nocturne").unwrap();
    let names: Vec<&str> = p.buckets.iter().map(|b| b.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "nocturne-media",
            "nocturne-dl",
            "nocturne-backups",
            "nocturne-private"
        ]
    );
    assert!(p
        .buckets
        .iter()
        .all(|b| b.token == format!("{}-rw", b.name)));
}

#[test]
fn plan_json_matches_golden_and_is_deterministic() {
    let a = plan("Nocturne").unwrap().to_json();
    let b = plan("nocturne").unwrap().to_json();
    assert_eq!(a, b);
    assert_eq!(a, include_str!("golden_plan.json"));
}

fn human() -> ProvisionToken {
    ProvisionToken {
        scope: TokenScope::Human,
    }
}

#[test]
fn create_refuses_without_yes_or_human_token() {
    let p = plan("Nocturne").unwrap();
    let agent = ProvisionToken {
        scope: TokenScope::Agent,
    };
    assert_eq!(
        authorize_create(&p, false, human()),
        Err(NamingError::MissingYes)
    );
    assert_eq!(
        authorize_create(&p, false, agent),
        Err(NamingError::MissingYes)
    );
    assert_eq!(
        authorize_create(&p, true, agent),
        Err(NamingError::NotHumanScope(TokenScope::Agent))
    );
    let ok = authorize_create(&p, true, human()).unwrap();
    assert_eq!(ok.plan(), &p);
}

#[test]
fn create_revalidates_a_tampered_plan() {
    let mut p = plan("Nocturne").unwrap();
    p.buckets[0].name = "nocturne.media".into();
    assert_eq!(
        authorize_create(&p, true, human()),
        Err(NamingError::Invalid {
            name: "nocturne.media".into(),
            rule: Rule::Dots
        })
    );
}
