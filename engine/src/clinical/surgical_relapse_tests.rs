use super::*;

const NMS: &str = "psy_nms_01";
const WRONG: &str = "craniotomy_hematoma";

fn game(id: &str) -> Game {
    let index = all_cases().iter().position(|c| c["id"] == id).unwrap();
    let mut g = Game {
        phase: "game".into(),
        department: all_cases()[index]["department"].as_str().unwrap().into(),
        mode: "endless".into(),
        level: 2,
        difficulty: "hard".into(),
        now: 1020,
        end: 2300,
        next_arrival: 2400,
        critical_enabled: true,
        ..Game::default()
    };
    g.spawn(index);
    g
}

fn act(g: &mut Game, kind: &str, choices: V) -> Result<(), String> {
    g.apply(&json!({"kind":kind,"i":0,"choices":choices}))
}

fn wait(g: &mut Game, due: i32) {
    while g.now < due {
        let before = g.now;
        g.apply(&json!({"kind":"standby_until_event"})).unwrap();
        assert!(g.now > before && g.now <= due);
    }
}

fn surgery(g: &mut Game, id: &str) {
    act(g, "surgery", json!([id])).unwrap();
    let due = g.patients[0].surgery_until;
    wait(g, due);
}

fn orders(g: &mut Game) {
    let c = g.patients[0].data();
    act(g, "drug", c["correctDrugIds"].clone()).unwrap();
    act(g, "device", c["correctDeviceIds"].clone()).unwrap();
}

fn completed(id: &str, wrong_dx: bool) -> Game {
    let mut g = game(id);
    let c = g.patients[0].data();
    act(
        &mut g,
        "diagnosis",
        if wrong_dx {
            json!(["heat_stroke"])
        } else {
            json!([c["correctDiagnosisId"]])
        },
    )
    .unwrap();
    if regimens::requires_review(c) {
        act(&mut g, "interview", json!([])).unwrap();
    }
    orders(&mut g);
    assert_eq!(g.patients[0].outcome, "improved");
    g
}

#[test]
fn unsafe_discharge_after_a_wrong_operation_retains_earned_credit_but_reports_current_relapse() {
    for (wrong_dx, credit) in [(false, 45), (true, 30)] {
        let mut g = completed(NMS, wrong_dx);
        surgery(&mut g, WRONG);
        act(&mut g, "discharge", json!([])).unwrap();
        let r = &g.patients[0].report;
        assert_eq!(r["breakdown"][0]["score"], credit);
        assert!(
            r["penalties"]
                .as_array()
                .unwrap()
                .iter()
                .any(|p| p["points"] == 30
                    && p["reason"].as_str().unwrap().contains("危重患者未稳定"))
        );
        let detail = r["breakdown"][0]["detail"].as_str().unwrap();
        assert!(
            detail.contains("未") && !detail.contains("治疗完整正确"),
            "{detail}"
        );
        assert_eq!(g.stats.wrong_surgeries, 1);
    }
}

#[test]
fn medication_rescue_after_surgical_relapse_restabilizes_once_without_rewriting_or_farming_first_credit(
) {
    for (wrong_dx, credit) in [(false, 45), (true, 30)] {
        let mut g = completed(NMS, wrong_dx);
        let c = g.patients[0].data();
        let tx_count = i32::from(!wrong_dx);
        // Start a second and a third genuine episode; neither starts a second treatment ledger.
        for episode in 2..=3 {
            surgery(&mut g, WRONG);
            assert_eq!(g.stats.wrong_surgeries, episode - 1);
            assert_eq!(g.patients[0].countdown, 40);
            assert!(!g.patients[0].critical_rescue_extension_used);
            assert_eq!(g.options(&g.patients[0])["treatment"]["canOrderDrug"], true);
            if wrong_dx && episode == 2 {
                act(&mut g, "diagnosis", json!([c["correctDiagnosisId"]])).unwrap();
            }
            let (coins, streak) = (g.coins, g.tx_streak);
            act(&mut g, "drug", c["correctDrugIds"].clone()).unwrap();
            assert!(!g.patients[0].stabilized && g.patients[0].critical_rescue_extension_used);
            g = Game::load(&serde_json::to_string(&g).unwrap()).unwrap();
            let before = g.now;
            let morale_before = number(&serde_json::to_value(&g.doctor).unwrap()["morale"]);
            act(&mut g, "device", c["correctDeviceIds"].clone()).unwrap();
            assert!(g.now > before);
            // Work and night fatigue do not raise morale. A second doctor's success bonus would.
            assert_eq!(
                number(&serde_json::to_value(&g.doctor).unwrap()["morale"]),
                morale_before
            );
            assert_eq!((g.patients[0].countdown, g.stats.stabilized), (0, episode));
            assert!(g.patients[0].stabilized && !g.patients[0].unstable);
            assert_eq!(g.patients[0].outcome, "improved");
            assert_eq!(
                (g.stats.correct_treatments, g.coins, g.tx_streak),
                (tx_count, coins, streak)
            );
            assert_eq!(g.patients[0].settled_score, credit);
            assert!(act(&mut g, "device", c["correctDeviceIds"].clone()).is_err());
            assert!(act(&mut g, "drug", c["correctDrugIds"].clone()).is_err());
        }
        act(&mut g, "discharge", json!([])).unwrap();
        let r = &g.patients[0].report;
        assert_eq!(r["breakdown"][0]["score"], credit);
        assert_eq!(r["penaltyTotal"], 0);
        if wrong_dx {
            assert!(r["breakdown"][0]["detail"]
                .as_str()
                .unwrap()
                .contains("诊断"));
        }
    }
}

#[test]
fn indicated_corrective_surgery_resolves_relapse_and_offsets_only_existing_surgery_penalty() {
    let mut g = completed("card_stemi_shock_01", false);
    surgery(&mut g, "rf_ablation");
    let coins = g.coins;
    assert_eq!(
        g.options(&g.patients[0])["treatment"]["canOrderDevice"],
        true
    );
    surgery(&mut g, "emergency_pci");
    assert!(g.patients[0].surgery_done && g.patients[0].treatment_complete());
    assert_eq!(
        (
            g.stats.wrong_surgeries,
            g.stats.successful_surgeries,
            g.stats.stabilized
        ),
        (0, 1, 2)
    );
    assert_eq!(
        (
            g.stats.correct_treatments,
            g.patients[0].settled_score,
            g.tx_streak,
            g.coins
        ),
        (1, 45, 1, coins)
    );
    assert_eq!(
        g.options(&g.patients[0])["treatment"]["drugBlockReason"],
        "completed"
    );
    assert_eq!(g.patients[0].surgery_history.len(), 2);
}

#[test]
fn discharged_patient_returning_on_same_record_can_reopen_a_previously_credited_treatment() {
    let mut g = game(NMS);
    let c = g.patients[0].data();
    act(&mut g, "diagnosis", json!([c["correctDiagnosisId"]])).unwrap();
    surgery(&mut g, WRONG); // No treatment credit exists yet: first success below must still count.
    orders(&mut g);
    assert_eq!(g.stats.correct_treatments, 1);
    act(&mut g, "discharge", json!([])).unwrap();
    assert_eq!(g.patients[0].monitor["shouldDeteriorate"], true);
    let report = g.patients[0].report.clone();
    g.patients[0].monitor["returnRoll"] = json!(0.0); // deterministic choice of the real return branch
    g.apply(&json!({"kind":"standby_until_event"})).unwrap();
    assert_eq!(g.patients[0].returns, 1);
    assert_eq!(g.patients[0].report, report);
    assert!(g.patients[0].critical && !g.patients[0].stabilized);
    let (coins, streak) = (g.coins, g.tx_streak);
    orders(&mut g);
    assert_eq!(
        (
            g.stats.correct_treatments,
            g.coins,
            g.tx_streak,
            g.stats.stabilized
        ),
        (1, coins, streak, 2)
    );
}

#[test]
fn actual_referral_rescue_does_not_double_count_a_surgical_relapse() {
    let mut g = game("exp_psy_old_carpenter");
    act(&mut g, "admit", json!([])).unwrap();
    for pass in 0..2 {
        if pass == 1 {
            surgery(&mut g, WRONG);
        }
        act(&mut g, "care", json!(["assessment"])).unwrap();
        let due = g.patients[0].pending_referral.as_ref().unwrap().due_at;
        let (coins, streak) = (g.coins, g.tx_streak);
        wait(&mut g, due);
        assert_eq!(g.stats.correct_treatments, 1);
        if pass == 1 {
            assert_eq!((g.coins, g.tx_streak), (coins, streak));
        }
    }
}

#[test]
fn actual_ward_rescue_does_not_double_count_a_surgical_relapse() {
    let mut g = game("psy_acute_toxic_delirium_huang");
    let c = g.patients[0].data();
    act(&mut g, "diagnosis", json!([c["correctDiagnosisId"]])).unwrap();
    for pass in 0..2 {
        if pass == 1 {
            surgery(&mut g, WRONG);
        }
        act(&mut g, "device", c["correctDeviceIds"].clone()).unwrap();
        assert!(
            !g.patients[0].ward_plan_complete(),
            "prior ward orders cannot complete this round"
        );
        if pass == 0 {
            act(&mut g, "admit", json!([])).unwrap();
            act(&mut g, "exam", c["wardPlan"]["requiredExamIds"].clone()).unwrap();
            while g.patients[0].status == "examining" {
                g.apply(&json!({"kind":"standby_until_event"})).unwrap();
            }
        }
        let (coins, streak) = (g.coins, g.tx_streak);
        if pass == 1 {
            // A later incomplete rescue must not leave its partial ward orders
            // active if the existing discharge monitor brings this same chart back.
            let mut partial = g.clone();
            act(&mut partial, "ward_plan", json!(["diazepam_iv"])).unwrap();
            let due = partial.patients[0].ward_plan_due_at;
            wait(&mut partial, due);
            assert!(!partial.patients[0].ward_plan_result.is_null());
            act(&mut partial, "discharge", json!([])).unwrap();
            partial.patients[0].monitor["returnRoll"] = json!(0.);
            partial
                .apply(&json!({"kind":"standby_until_event"}))
                .unwrap();
            assert_eq!(partial.patients[0].returns, 1);
            assert!(partial.patients[0].ward_plan_result.is_null());
            assert_eq!(partial.patients[0].settled_score, 43);
        }
        act(
            &mut g,
            "ward_plan",
            json!(["lorazepam_iv", "icu", "renal_support"]),
        )
        .unwrap();
        let due = g.patients[0].ward_plan_due_at;
        wait(&mut g, due);
        assert!(g.patients[0].ward_plan_complete());
        assert_eq!(
            (g.stats.correct_treatments, g.patients[0].settled_score),
            (1, 43)
        );
        if pass == 1 {
            assert_eq!((g.coins, g.tx_streak), (coins, streak));
        }
    }
}

#[test]
fn mild_ward_relapse_is_an_unstable_discharge_even_without_a_critical_face() {
    let mut g = completed("psy_anxiety_01", false);
    act(&mut g, "admit", json!([])).unwrap();
    surgery(&mut g, WRONG);
    assert!(g.patients[0].unstable && !g.patients[0].critical && !unstable_face(&g.patients[0]));
    act(&mut g, "discharge", json!([])).unwrap();
    assert_eq!(g.stats.unstable_discharges, 1);
    assert!(g.patients[0].report["breakdown"][0]["detail"]
        .as_str()
        .unwrap()
        .contains("未完成"));
}
