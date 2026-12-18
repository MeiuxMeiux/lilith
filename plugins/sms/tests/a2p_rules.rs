//! W5-09 content rules: the Nocturne fixture passes; each broken field names its rule.
use crate::common;

use common::a2p::{brand, campaign};
use lilith_plugin_sms::a2p_rules;

fn camp(f: impl FnOnce(&mut lilith_plugin_sms::a2p_form::Campaign)) -> Vec<&'static str> {
    let mut c = campaign();
    f(&mut c);
    a2p_rules::campaign(&brand(), &c)
}

#[test]
fn fixture_passes_every_rule() {
    assert!(a2p_rules::brand(&brand()).is_empty());
    assert!(a2p_rules::campaign(&brand(), &campaign()).is_empty());
}

#[test]
fn brand_rules() {
    let mut b = brand();
    b.website = "http://nocturne.example".into();
    b.country = "CA".into();
    b.vertical = "casino".into();
    b.display_name = "N".into();
    b.legal_name = "Nocturne\u{7}".into();
    assert_eq!(
        a2p_rules::brand(&b),
        [
            "text.control",
            "brand.display_name",
            "brand.website",
            "brand.vertical",
            "brand.country"
        ]
    );
}

#[test]
fn opt_out_text_rules() {
    assert_eq!(
        camp(|c| c.opt_out_reply = "Nocturne: ok bye now.".into()),
        ["opt_out.confirm"]
    );
    assert_eq!(
        camp(|c| c.opt_out_reply = "You are unsubscribed. Bye.".into()),
        ["opt_out.brand"]
    );
    let long = format!("Nocturne: unsubscribed. {}", "x".repeat(160));
    assert_eq!(camp(|c| c.opt_out_reply = long), ["opt_out.length"]);
    let h = "Nocturne: help at support@nocturne.example.";
    assert_eq!(camp(|c| c.help_reply = h.into()), ["help.stop"]);
    let h = "Nocturne: ask us anything. Reply STOP to end.";
    assert_eq!(camp(|c| c.help_reply = h.into()), ["help.contact"]);
    let h = "Nocturne: call 555 010 0199. Reply STOP to end.";
    assert!(camp(|c| c.help_reply = h.into()).is_empty());
}

#[test]
fn consent_copy_rules() {
    let bare = "Sign up for texts from Nocturne about your account and more news.";
    assert_eq!(
        camp(|c| c.consent = bare.into()),
        [
            "consent.rates",
            "consent.frequency",
            "consent.stop",
            "consent.help"
        ]
    );
    let nonstop = campaign().consent.replace("STOP", "nonstop");
    assert_eq!(camp(|c| c.consent = nonstop), ["consent.stop"]);
    let other = campaign().consent.replace("Nocturne", "Someone");
    assert_eq!(camp(|c| c.consent = other), ["consent.brand"]);
    let longhand = campaign().consent.replace("Msg & data", "Message and data");
    assert!(camp(|c| c.consent = longhand).is_empty());
}

#[test]
fn sample_message_rules() {
    assert_eq!(camp(|c| c.samples.truncate(1)), ["samples.count"]);
    let dup = campaign().samples[0].clone();
    assert_eq!(
        camp(|c| c.samples[1] = dup.to_uppercase()),
        ["samples.distinct"]
    );
    let short = "Nocturne: see https://bit.ly/x1 now";
    assert_eq!(camp(|c| c.samples[1] = short.into()), ["samples.shortener"]);
    let www = "Nocturne: see www.tinyurl.com/x1 now";
    assert_eq!(camp(|c| c.samples[1] = www.into()), ["samples.shortener"]);
    let own = "Nocturne: see https://nocturne.example/t.co now";
    assert!(camp(|c| c.samples[1] = own.into()).is_empty());
    let unnamed = "Your export is ready to download now.";
    assert_eq!(camp(|c| c.samples[1] = unnamed.into()), ["samples.brand"]);
    assert_eq!(
        camp(|c| c.samples[1] = "Nocturne: hi".into()),
        ["samples.length"]
    );
    let no_stop = |c: &mut lilith_plugin_sms::a2p_form::Campaign| {
        c.use_case = "marketing".into();
        c.samples = vec![
            "Nocturne: new skins are out today.".into(),
            "Nocturne: weekend sale on packs.".into(),
        ];
    };
    assert_eq!(camp(no_stop), ["samples.stop"]);
    assert_eq!(
        camp(|c| c.use_case = "gambling".into()),
        ["campaign.use_case"]
    );
    assert_eq!(
        camp(|c| c.description = "Alerts.".into()),
        ["campaign.description"]
    );
}
