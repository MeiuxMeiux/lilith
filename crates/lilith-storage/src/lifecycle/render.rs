//! Render a [`Lifecycle`] to provider rule documents. Pure and deterministic.

use super::xml::Xml;
use super::{Action, Lifecycle, Provider};

const S3_NS: &str = " xmlns=\"http://s3.amazonaws.com/doc/2006-03-01/\"";

/// The document for `provider`.
pub fn render(lc: &Lifecycle, provider: Provider) -> String {
    match provider {
        Provider::R2 => render_r2(lc),
        Provider::Gcs => render_gcs(lc),
    }
}

/// R2: S3 `PutBucketLifecycleConfiguration` XML.
pub fn render_r2(lc: &Lifecycle) -> String {
    let mut x = Xml::doc();
    x.open("LifecycleConfiguration", S3_NS);
    for r in lc.rules() {
        x.open("Rule", "");
        x.text("ID", r.id());
        x.open("Filter", "");
        x.text("Prefix", r.prefix());
        x.close("Filter");
        x.text("Status", "Enabled");
        let days = r.days().to_string();
        match r.action() {
            Action::Expire => {
                x.open("Expiration", "");
                x.text("Days", &days);
                x.close("Expiration");
            }
            Action::AbortMultipart => {
                x.open("AbortIncompleteMultipartUpload", "");
                x.text("DaysAfterInitiation", &days);
                x.close("AbortIncompleteMultipartUpload");
            }
        }
        x.close("Rule");
    }
    x.close("LifecycleConfiguration");
    x.finish()
}

/// GCS: XML API (interop) lifecycle document. GCS rules carry no id; order follows ids.
pub fn render_gcs(lc: &Lifecycle) -> String {
    let mut x = Xml::doc();
    x.open("LifecycleConfiguration", "");
    for r in lc.rules() {
        x.open("Rule", "");
        x.open("Action", "");
        x.empty(match r.action() {
            Action::Expire => "Delete",
            Action::AbortMultipart => "AbortIncompleteMultipartUpload",
        });
        x.close("Action");
        x.open("Condition", "");
        x.text("Age", &r.days().to_string());
        if !r.prefix().is_empty() {
            x.text("MatchesPrefix", r.prefix());
        }
        x.close("Condition");
        x.close("Rule");
    }
    x.close("LifecycleConfiguration");
    x.finish()
}
