//! W5-09 golden dry runs: per step, exactly what would be sent, where, at what cost,
//! under which hash. Pure: no provider, no store.
use crate::common;

use common::a2p::{brand, campaign};
use common::config;
use lilith_ledger::prices::Prices;
use lilith_plugin_sms::{a2p_dry_run, A2pError, A2pStep};
use serde_json::json;

const BRAND_HASH: &str = "2fb27fa4742a0aa8b9f4c91df73bc3a308eabd4e3618318970ea3bdaf5f37d47";
const CAMPAIGN_HASH: &str = "e86035ceb7729596db6aa9bf16e4fb4ba463d800a49fec212956ebb18266d5a0";

#[test]
fn brand_plan_is_golden() {
    let p = a2p_dry_run(
        A2pStep::Brand,
        &config(),
        &brand(),
        None,
        &Prices::builtin(),
    )
    .unwrap();
    assert_eq!((p.method, p.endpoint), ("POST", "/a2p/brands"));
    let want = json!({ "label": "lilith:nocturne:brand", "legal_name": "Nocturne Labs LLC",
        "display_name": "Nocturne", "website": "https://nocturne.example/sms",
        "vertical": "technology", "country": "US" });
    assert_eq!(p.body, want);
    assert_eq!((p.cost.once_micros, p.cost.month_micros), (4_000_000, 0));
    assert_eq!(p.hash, BRAND_HASH);
    assert!(
        !p.view().to_string().contains(common::ACCOUNT),
        "the view never shows the account"
    );
}

#[test]
fn campaign_plan_is_golden() {
    let (b, c) = (brand(), campaign());
    let p = a2p_dry_run(
        A2pStep::Campaign,
        &config(),
        &b,
        Some(&c),
        &Prices::builtin(),
    )
    .unwrap();
    assert_eq!((p.method, p.endpoint), ("POST", "/a2p/campaigns"));
    let want = json!({ "label": "lilith:nocturne:campaign", "brand_label": "lilith:nocturne:brand",
        "use_case": "account_notification", "description": c.description, "samples": c.samples,
        "consent": c.consent, "opt_out_reply": c.opt_out_reply, "help_reply": c.help_reply,
        "opt_out_keywords": ["STOP", "UNSUBSCRIBE", "CANCEL", "END", "QUIT"],
        "help_keywords": ["HELP", "INFO"] });
    assert_eq!(p.body, want);
    assert_eq!(
        (p.cost.once_micros, p.cost.month_micros),
        (15_000_000, 10_000_000)
    );
    assert_eq!(p.cost.due_now(), 25_000_000);
    assert_eq!(p.hash, CAMPAIGN_HASH);
}

#[test]
fn hash_binds_account_and_content() {
    let pr = Prices::builtin();
    let base = a2p_dry_run(A2pStep::Brand, &config(), &brand(), None, &pr).unwrap();
    let mut other = config();
    other.account = "acct-other".into();
    let moved = a2p_dry_run(A2pStep::Brand, &other, &brand(), None, &pr).unwrap();
    assert_eq!(base.body, moved.body);
    assert_ne!(base.hash, moved.hash);
    let mut b = brand();
    b.legal_name = "Nocturne Labs Inc".into();
    assert_ne!(
        a2p_dry_run(A2pStep::Brand, &config(), &b, None, &pr)
            .unwrap()
            .hash,
        base.hash
    );
}

#[test]
fn rules_refuse_a_plan() {
    let pr = Prices::builtin();
    let mut c = campaign();
    c.consent = c.consent.replace("Msg & data rates may apply.", "");
    let e = a2p_dry_run(A2pStep::Campaign, &config(), &brand(), Some(&c), &pr).unwrap_err();
    assert!(
        matches!(e, A2pError::Rules(ref r) if r == &["consent.rates"]),
        "{e:?}"
    );
    let e = a2p_dry_run(A2pStep::Campaign, &config(), &brand(), None, &pr).unwrap_err();
    assert!(matches!(e, A2pError::NoCampaign));
    let mut b = brand();
    b.country = "GB".into();
    let e = a2p_dry_run(A2pStep::Campaign, &config(), &b, Some(&campaign()), &pr).unwrap_err();
    assert!(
        matches!(e, A2pError::Rules(ref r) if r == &["brand.country"]),
        "{e:?}"
    );
}
