use super::*;

const DIFFICULTIES: [&str; 4] = ["easy", "normal", "hard", "hell"];

fn case(id: &str) -> usize {
    all_cases().iter().position(|c| c["id"] == id).unwrap()
}

fn game(index: usize, difficulty: &str) -> Game {
    let mut g = Game {
        phase: "game".into(),
        mode: "endless".into(),
        level: 2,
        department: all_cases()[index]["department"].as_str().unwrap().into(),
        now: 1020,
        end: 1920,
        difficulty: difficulty.into(),
        critical_enabled: true,
        ..Game::default()
    };
    g.spawn(index);
    g
}

fn act(g: &mut Game, kind: &str, choices: &[&str]) -> Result<(), String> {
    g.apply(&json!({"kind":kind,"i":0,"choices":choices}))
}

fn target(c: &V) -> &str {
    c["diagnosisOptions"].as_array().unwrap().iter().find(|d| d["id"] == c["correctDiagnosisId"]).unwrap()
        ["primaryDept"]
        .as_str()
        .unwrap()
}

fn cross_cases() -> Vec<usize> {
    all_cases()
        .iter()
        .enumerate()
        .filter(|(_, c)| !c["wardPlan"].is_object() && target(c) != c["department"].as_str().unwrap())
        .map(|(i, _)| i)
        .collect()
}

#[test]
fn matching_an_incorrect_selected_diagnosis_cannot_stop_a_real_critical_deadline() {
    // Same authored case, wrong diagnosis, difficulty, shift and natural spawn as the browser repro.
    let mut g = game(case("psy_nms_01"), "hard");
    assert!(g.patients[0].critical && !g.patients[0].stabilized);
    assert_eq!(g.patients[0].countdown, 55);
    assert!(g.options(&g.patients[0])["diagnosis"]
        .as_array()
        .unwrap()
        .iter()
        .any(|d| d["id"] == "heat_stroke"));
    act(&mut g, "diagnosis", &["heat_stroke"]).unwrap();
    assert_eq!(g.patients[0].correct, Some(false));
    assert_eq!(g.patients[0].countdown, 45);
    for dept in ["general_internal", "dermatology"] {
        let mut trial = g.clone();
        let now = trial.now;
        act(&mut trial, "consult", &[dept]).unwrap();
        let p = &trial.patients[0];
        assert!(!p.consulted && !p.stabilized && !p.critical_rescue_extension_used, "{dept}");
        assert_eq!((trial.stats.consults, trial.stats.wrong_treatments, trial.stats.stabilized), (0, 1, 0));
        assert_eq!((trial.now - now, p.countdown, p.settled_score), (30, 15, 0));
        assert_eq!(p.clinical_feedback.as_ref().unwrap().kind, ClinicalFeedbackKind::Consult);
        trial.advance(15, false);
        assert_eq!(trial.patients[0].status, "deceased");
        assert_eq!(trial.stats.deaths, 1);
    }
    for invalid in ["psychiatry", "bogus"] {
        let now = g.now;
        assert!(act(&mut g, "consult", &[invalid]).is_err());
        assert_eq!((g.now, g.stats.consults, g.stats.wrong_treatments), (now, 0, 0));
    }
    // The persisted flag alone is not proof of a matching authored diagnosis.
    g.patients[0].correct = Some(true);
    act(&mut g, "consult", &["general_internal"]).unwrap();
    assert_eq!(g.stats.consults, 0);
    assert!(!g.patients[0].stabilized);
}

#[test]
fn correct_ordinary_consultation_only_earns_credit_once_per_visit_including_after_reload() {
    let cases = cross_cases();
    assert_eq!(cases.len(), 8);
    for (difficulty, cost) in DIFFICULTIES.into_iter().zip([20, 25, 30, 35]) {
        for &index in &cases {
            let c = &all_cases()[index];
            let mut g = game(index, difficulty);
            act(&mut g, "diagnosis", &[c["correctDiagnosisId"].as_str().unwrap()]).unwrap();
            let dept = target(c);
            let mut wrong = g.clone();
            let wrong_now = wrong.now;
            act(&mut wrong, "consult", &["dermatology"]).unwrap();
            assert_eq!(
                (wrong.now - wrong_now, wrong.stats.consults, wrong.stats.wrong_treatments),
                (cost, 0, 1)
            );
            assert!(!wrong.patients[0].consulted && !wrong.patients[0].stabilized);

            let now = g.now;
            act(&mut g, "consult", &[dept]).unwrap();
            assert!(g.patients[0].consulted && g.patients[0].stabilized);
            assert_eq!(
                (g.now - now, g.stats.consults, g.patients[0].settled_score, g.stats.correct_treatments),
                (cost, 1, 0, 0)
            );
            assert_eq!(g.stats.stabilized, i32::from(g.patients[0].critical));
            for mut again in [g.clone(), Game::load(&serde_json::to_string(&g).unwrap()).unwrap()] {
                let before = (
                    again.now,
                    again.score,
                    again.stats.consults,
                    again.stats.stabilized,
                    again.stats.wrong_treatments,
                );
                assert!(act(&mut again, "consult", &[dept]).is_err(), "{} / {difficulty}", c["id"]);
                assert_eq!(
                    (
                        again.now,
                        again.score,
                        again.stats.consults,
                        again.stats.stabilized,
                        again.stats.wrong_treatments
                    ),
                    before
                );
            }
        }
    }
}

fn treat(g: &mut Game, c: &V) {
    if regimens::requires_review(c) {
        act(g, "interview", &[]).unwrap();
    }
    for (key, kind) in [("correctDrugIds", "drug"), ("correctDeviceIds", "device")] {
        let choices = ids(c, key);
        if !choices.is_empty() {
            act(g, kind, &choices.iter().map(String::as_str).collect::<Vec<_>>()).unwrap();
        }
    }
}

#[test]
fn all_four_critical_cross_department_cases_count_one_stabilization_in_either_order() {
    let cases = cross_cases()
        .into_iter()
        .filter(|&i| {
            let c = &all_cases()[i];
            c["critical"] == true || c["canBecomeCritical"] == true
        })
        .collect::<Vec<_>>();
    assert_eq!(cases.len(), 4);
    for difficulty in DIFFICULTIES {
        for &index in &cases {
            let c = &all_cases()[index];
            let mut seed = game(index, difficulty);
            for _ in 0..250 {
                if seed.patients[0].critical {
                    break;
                }
                seed.advance(1, false);
            }
            assert!(seed.patients[0].critical && seed.patients[0].countdown > 0);
            act(&mut seed, "diagnosis", &[c["correctDiagnosisId"].as_str().unwrap()]).unwrap();
            for consult_first in [false, true] {
                let mut g = seed.clone();
                if !consult_first {
                    treat(&mut g, c);
                }
                act(&mut g, "consult", &[target(c)]).unwrap();
                assert_eq!(
                    (g.stats.stabilized, g.patients[0].countdown),
                    (1, 0),
                    "{} / {difficulty} / {consult_first}",
                    c["id"]
                );
                if consult_first {
                    treat(&mut g, c);
                }
                assert_eq!(
                    (
                        g.stats.stabilized,
                        g.stats.consults,
                        g.stats.correct_treatments,
                        g.patients[0].settled_score
                    ),
                    (1, 1, 1, 45)
                );
                assert!(g.patients[0].stabilized && g.patients[0].status == "active");
            }
        }
    }
}

#[test]
fn ward_consultation_remains_advisory_revisitable_and_subject_to_ward_penalties() {
    let mut g = game(case("psy_acute_toxic_delirium_huang"), "hard");
    let dx = g.patients[0].data()["correctDiagnosisId"].as_str().unwrap();
    act(&mut g, "diagnosis", &[dx]).unwrap();
    let now = g.now;
    let mut wrong = g.clone();
    act(&mut wrong, "consult", &["dermatology"]).unwrap();
    assert_eq!((wrong.now - now, wrong.stats.consults, wrong.patients[0].ward_order_penalty), (30, 0, 3));
    act(&mut g, "consult", &["nephrology"]).unwrap();
    assert!(g.patients[0].consulted && !g.patients[0].stabilized);
    assert_eq!(
        (g.now - now, g.stats.consults, g.stats.stabilized, g.patients[0].ward_order_penalty),
        (30, 1, 0, 0)
    );
    act(&mut g, "device", &["monitor_multi", "bp_monitor", "pulse_oximeter"]).unwrap();
    let monitored = g.now;
    act(&mut g, "consult", &["nephrology"]).unwrap();
    assert_eq!((g.now - monitored, g.stats.consults, g.stats.stabilized), (30, 1, 1));
}
