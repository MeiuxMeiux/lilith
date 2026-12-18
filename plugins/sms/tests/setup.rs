//! W5-12a setup wizard: dry run, approvals, resume, adoption, label guard, keeper gate,
//! $0 cap. Fake provider only; temp-file store; integer micro-dollars.
use crate::common;

use std::sync::Arc;

use common::{config, rig, Rig, ACCOUNT, NOW};
use lilith_ledger::prices::Prices;
use lilith_plugin_sms::{Approval, Config, FakeSetup, Setup, SetupError, Step, StepPlan};

fn wizard(r: &Rig, fake: &Arc<FakeSetup>, cfg: Config) -> Setup {
    let (st, f, b) = (r.walled(), fake.clone(), Arc::new(r.ledger.clone()));
    Setup::new(st, f, b, cfg, Prices::builtin(), Arc::new(|| NOW))
}

/// A $50 month cap on the setup scope (fixture row).
fn fund(r: &Rig) {
    let sql = "INSERT INTO ledger_caps (scope, period, cap_micros, set_ms, set_by)
               VALUES ('sms:setup', 'month', 50000000, 0, 'fixture')";
    r.store.write(|t| t.execute(sql, [])).unwrap();
}

fn approve(s: &Setup, step: Step) -> Approval {
    Approval::of(s.plan().unwrap().get(step).unwrap())
}

fn run(s: &Setup, steps: &[Step]) {
    for &st in steps {
        s.apply(st, Some(&approve(s, st)), None, "owner").unwrap();
    }
}

fn creates(f: &FakeSetup) -> usize {
    f.calls().iter().filter(|c| c.op == "create").count()
}

#[test]
fn dry_run_lists_six_priced_steps_and_calls_nothing() {
    let (r, fake) = (rig(), Arc::new(FakeSetup::new(ACCOUNT)));
    let plan = wizard(&r, &fake, config()).plan().unwrap();
    let order: Vec<Step> = plan.steps.iter().map(|s| s.step).collect();
    assert_eq!(order, Step::ALL.to_vec());
    let p = Prices::builtin();
    let u = |k: &str| p.unit(k).unwrap();
    let t = plan.total();
    assert_eq!(t.once_micros, u("sms.brand_once") + u("sms.campaign_once"));
    assert_eq!(
        t.month_micros,
        u("sms.campaign_month") + u("sms.number_month")
    );
    let sum: u64 = plan.steps.iter().map(|s| s.cost.due_now()).sum();
    assert_eq!(sum, t.once_micros + t.month_micros);
    let ok = |s: &StepPlan| s.label == format!("lilith:nocturne:{}", s.step.as_str());
    assert!(plan.steps.iter().all(|s| ok(s) && s.hash.len() == 64));
    assert!(fake.calls().is_empty());
}

#[test]
fn apply_needs_a_current_approval_for_that_step() {
    let (r, fake) = (rig(), Arc::new(FakeSetup::new(ACCOUNT)));
    let s = wizard(&r, &fake, config());
    let e = s.apply(Step::Subaccount, None, None, "owner").unwrap_err();
    assert!(matches!(e, SetupError::NoApproval("subaccount")));
    let other = approve(&s, Step::Brand);
    let e = s.apply(Step::Subaccount, Some(&other), None, "owner");
    assert!(matches!(e, Err(SetupError::StaleApproval(_))));
    // The plan changed (new instance -> new labels): the old approval is void.
    let old = approve(&s, Step::Subaccount);
    let cfg = Config {
        instance: "nocturne-b".into(),
        ..config()
    };
    let changed = wizard(&r, &fake, cfg);
    let e = changed.apply(Step::Subaccount, Some(&old), None, "owner");
    assert!(matches!(e, Err(SetupError::StaleApproval(_))));
    let e = s.apply(Step::Brand, Some(&other), None, "owner");
    assert!(matches!(e, Err(SetupError::OutOfOrder { .. })));
    assert!(fake.calls().is_empty());
}

#[test]
fn crash_after_step_three_resumes_at_four() {
    let (r, fake) = (rig(), Arc::new(FakeSetup::new(ACCOUNT)));
    fund(&r);
    run(&wizard(&r, &fake, config()), &Step::ALL[..3]);
    assert_eq!(creates(&fake), 3);
    let again = wizard(&r, &fake, config()); // after the "crash": a fresh wizard
    assert_eq!(again.next().unwrap(), Some(Step::Service));
    run(&again, &Step::ALL); // 1..3 return their rows without a provider call
    assert_eq!(fake.resources().len(), 6);
    assert_eq!(creates(&fake), 6);
    assert_eq!(again.next().unwrap(), None);
    assert_eq!(again.applied().unwrap().len(), 6);
}

#[test]
fn rerun_adopts_labelled_resources_without_duplicates() {
    let (r, fake) = (rig(), Arc::new(FakeSetup::new(ACCOUNT)));
    fund(&r);
    run(&wizard(&r, &fake, config()), &Step::ALL);
    let lost = rig(); // progress lost, provider still holds our labelled resources
    let s = wizard(&lost, &fake, config());
    run(&s, &Step::ALL);
    assert_eq!(fake.resources().len(), 6);
    assert_eq!(creates(&fake), 6);
    assert!(s.applied().unwrap().iter().all(|a| a.adopted));
}

#[test]
fn unlabelled_resources_are_never_touched() {
    let seeded = FakeSetup::new(ACCOUNT)
        .with(Step::Number, "pn-legacy", "")
        .with(Step::Service, "svc-other", "lilith:other:service");
    let (r, fake) = (rig(), Arc::new(seeded));
    fund(&r);
    let s = wizard(&r, &fake, config());
    assert!(s.adoptable(Step::Number).unwrap().is_empty());
    run(&s, &Step::ALL);
    assert_eq!(fake.touched("pn-legacy"), 0);
    assert_eq!(fake.touched("svc-other"), 0);
    assert_eq!(fake.resources().len(), 8);
}

#[test]
fn live_provider_is_keeper_only() {
    let (r, fake) = (rig(), Arc::new(FakeSetup::new(ACCOUNT).as_live()));
    fund(&r);
    let s = wizard(&r, &fake, config());
    let e = s.apply(
        Step::Subaccount,
        Some(&approve(&s, Step::Subaccount)),
        None,
        "owner",
    );
    assert!(matches!(e, Err(SetupError::KeeperOnly)));
    assert!(fake.calls().is_empty());
}

#[test]
fn zero_cap_refuses_every_paid_step() {
    let (r, fake) = (rig(), Arc::new(FakeSetup::new(ACCOUNT)));
    let s = wizard(&r, &fake, config());
    run(&s, &[Step::Subaccount]); // free: no reserve
    let e = s.apply(Step::Brand, Some(&approve(&s, Step::Brand)), None, "owner");
    assert!(matches!(e, Err(SetupError::Budget(_))));
    assert_eq!(creates(&fake), 1);
    assert_eq!(s.next().unwrap(), Some(Step::Brand));
}
