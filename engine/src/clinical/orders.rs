//! Ordinary medication and device submission and treatment settlement.
//! Eligibility is queried through the established C1 predicates.
use super::*;

pub(super) fn harmful(p: &Patient) -> i32 {
    let drugs = ids(p.data(), "decoyDrugIds");
    let devices = ids(p.data(), "decoyDeviceIds");
    (p.drugs.iter().filter(|d| drugs.contains(d)).count()
        + p.devices.iter().filter(|d| devices.contains(d)).count()) as i32
}


impl Patient {
    // A former care-only case may already have completed its required monitoring
    // before it gained a prescription route. Count only the same verified devices.
    fn reuse_preconversion_monitoring(&mut self) {
        let c = self.data();
        if self.treatment_tier != "monitoring"
            || self.outcome != "partial"
            || !self.stabilized
            || self.unstable
            || self.correct != Some(true)
            || c["correctDiagnosisId"] != self.diagnosis
            || !self.report.is_null()
            || self.devices_confirmed
            || !self.devices.is_empty()
            || !self.settled_drugs.is_empty()
            || c["wardPlan"].is_object()
            || c["carePlan"].as_array().is_some_and(|rows| !rows.is_empty())
            || !regimens::has_medication_route(c)
        {
            return;
        }
        let needed = ids(c, "correctDeviceIds");
        if !needed.is_empty()
            && needed.len() == self.settled_devices.len()
            && needed.iter().all(|id| self.settled_devices.contains(id))
        {
            self.devices = needed;
            self.devices_confirmed = true;
        }
    }

}

impl Game {
    pub(super) fn submit_orders(&mut self, i: usize, kind: &str, choices: Vec<String>) -> Result<ClinicalEffect, String> {
        let overlap = self.overlap_extension(i);
        let p = &mut self.patients[i];
        let c = p.data();
        let cost = {
            if kind == "drug" {
                if !regimens::has_medication_route(c) {
                    return Err("本病例没有用药治疗路线".into());
                }
                if !p.medication_ready() {
                    return Err(format!(
                        "用药前请完成：{}",
                        p.medication_missing().join("、")
                    ));
                }
                if regimens::single_selection(c) {
                    single_choice(&choices)?;
                }
            } else if ids(c, "correctDeviceIds").is_empty() || choices.is_empty() {
                return Err("本病例没有可提交的仪器医嘱".into());
            }
            if p.outcome == "improved" {
                return Err("患者已完成有效治疗".into());
            }
            if kind == "drug" {
                if choices.is_empty() || p.diagnosis.is_empty() {
                    return Err("请先诊断并选择药物".into());
                }
                p.reuse_preconversion_monitoring();
                p.drugs = choices;
                p.drugs_confirmed = true;
            } else {
                p.devices = choices;
                p.devices_confirmed = true;
            }
            p.referral.clear();
            p.clear_feedback(ClinicalFeedbackKind::Treatment);
            // Evaluation can consume the selections, stabilize the patient, or apply
            // a correction. Capture eligibility first but keep ordinary settlement first.
            let eligible = qualifies_rescue_extension(p, kind);
            self.evaluate_orders(i);
            self.grant_rescue_extension(i, eligible, overlap);
            if kind == "drug" {
                5
            } else {
                10
            }
        };
        Ok(ClinicalEffect::Advance(cost))
    }

    fn evaluate_orders(&mut self, i: usize) {
        let p = &mut self.patients[i];
        let c = p.data();
        let plans = regimens::scored_plans(p);
        let devices = ids(c, "correctDeviceIds");
        if (regimens::has_medication_route(c) && !p.drugs_confirmed)
            || (!devices.is_empty() && !p.devices_confirmed)
        {
            return;
        }
        let extra_devices = p.devices.iter().filter(|d| !devices.contains(d)).count() as i32;
        let drug_plan = plans
            .iter()
            .filter(|plan| plan.drugs.iter().all(|id| p.drugs.contains(id)))
            .min_by_key(|plan| (plan.penalty, std::cmp::Reverse(plan.drugs.len())));
        let complete = drug_plan.filter(|_| devices.iter().all(|id| p.devices.contains(id)));
        // In care-only cases, devices stabilize the patient but cannot replace the care plan.
        if !devices.is_empty()
            && !regimens::has_medication_route(c)
            && c["carePlan"]
                .as_array()
                .is_some_and(|plans| !plans.is_empty())
            && complete.is_some()
            && harmful(p) == 0
        {
            if p.critical && !p.stabilized {
                self.stats.stabilized += 1;
            }
            p.stabilized = true;
            p.unstable = false;
            p.resolve_postoperative_instability();
            p.countdown = 0;
            p.outcome = "partial".into();
            // Reconfirming the same monitoring order is free. Charge only
            // additions to an active order, before referral consumes it.
            let added = p.devices.iter().filter(|id| !devices.contains(id)
                && (p.treatment_tier != "monitoring" || !p.settled_devices.contains(id))).count();
            self.doctor.excess(&mut self.coins, self.now, p, added as i32);
            p.treatment_tier = "monitoring".into();
            p.settled_devices = std::mem::take(&mut p.devices);
            p.devices_confirmed = false;
            p.settled_score = treatment_score(p).0;
            let base = if let Some(credit) = &p.first_treatment_credit {
                format!("{}；{}。", device_stage_feedback(c), retained_credit_label(credit))
            } else {
                format!("{}。", device_stage_feedback(c))
            };
            if extra_devices > 0 {
                // The extra-order warning stays relevant even after the later
                // referral. Do not persist the transient "still needs referral" text.
                let warning = order_warnings(0, 0, extra_devices);
                p.clinical_feedback = Some(ClinicalFeedback {
                    kind: ClinicalFeedbackKind::Treatment, text: warning.clone(), hint_text: None,
                });
                self.emit("change", Some(i), format!("{base}{warning}"));
            } else {
                p.clear_feedback(ClinicalFeedbackKind::Treatment);
                self.emit("change", Some(i), base);
            }
            return;
        }
        let mut reward = None;
        let corrective;
        let mut hint_result = None;
        let result = if let Some(plan) = complete {
            let wrong_dx = p.correct != Some(true);
            p.treated_wrong_dx = wrong_dx;
            if p.critical {
                if !p.stabilized {
                    self.stats.stabilized += 1;
                }
                p.countdown = 0;
            } else if c["canBecomeCritical"] == true {
                p.prevented = true;
            }
            p.stabilized = true;
            p.unstable = false;
            p.resolve_postoperative_instability();
            if unstable_face(p) {
                p.face = "F1".into();
            }
            p.outcome = "improved".into();
            p.treatment_tier = plan.tier.into();
            p.harmful = harmful(p);
            let decoys = ids(c, "decoyDrugIds");
            let helpful: std::collections::HashSet<&str> = plans
                .iter()
                .flat_map(|pl| pl.drugs.iter().map(String::as_str))
                .filter(|id| *id != "no_drug" && !decoys.iter().any(|d| d == id))
                .collect();
            p.helpful_extras = p
                .drugs
                .iter()
                .filter(|d| !plan.drugs.contains(d) && helpful.contains(d.as_str()))
                .count() as i32;
            p.extras = p
                .drugs
                .iter()
                .filter(|d| {
                    !plan.drugs.contains(d)
                        && !helpful.contains(d.as_str())
                        && !decoys.contains(d)
                        && d.as_str() != "no_drug"
                })
                .count() as i32;
            self.stats.harmful += p.harmful;
            self.stats.extras += p.extras;
            // 沿用原版的复杂度上限，治疗成功只降低一级严重程度。
            p.severity = (p.severity - 1).max(0);
            let extra_drugs =
                p.extras + p.drugs.iter().filter(|d| decoys.contains(d)).count() as i32;
            if !p.drugs.is_empty() || !p.devices.is_empty() {
                p.settled_drugs = p.drugs.clone();
                p.settled_devices = p.devices.clone();
            }
            let (tx_pts, _) = treatment_score(p);
            p.settled_score = tx_pts;
            // The credited plan, rather than a risky extra selected alongside it,
            // determines whether this was a no-drug disposition.
            let matched_no_drug = plan.drugs.len() == 1 && plan.drugs[0] == "no_drug";
            reward = Some((extra_drugs + extra_devices, matched_no_drug));
            let base = if let Some(credit) = &p.first_treatment_credit {
                format!("{}；{}，不重复奖励", credited_episode_status(p), retained_credit_label(credit))
            } else {
                completed_treatment_feedback(p, plan.penalty, tx_pts)
            };
            // Keep existing outcome and score; risk and unnecessary choices are
            // important even when the required combination was present.
            let risky_devices = ids(c, "decoyDeviceIds");
            let extra_nonrisk_devices = p.devices.iter()
                .filter(|d| !devices.contains(d) && !risky_devices.contains(d)).count() as i32;
            let warning = order_warnings(p.harmful, p.extras, extra_nonrisk_devices);
            corrective = wrong_dx || !warning.is_empty();
            if warning.is_empty() { base } else { format!("{base}。{warning}") }
        } else {
            corrective = true;
            let decoy = ids(c, "decoyDrugIds").iter().any(|id| p.drugs.contains(id))
                || ids(c, "decoyDeviceIds").iter().any(|id| p.devices.contains(id));
            let extra_warning = if decoy { String::new() } else { order_warnings(0, 0, extra_devices) };
            let clue = if decoy {
                "处方包含不适用或存在风险的药物/仪器，请核对禁忌与适应症。".to_owned()
            } else {
                incomplete_order_clue(
                    p,
                    &plans,
                    drug_plan.is_some(),
                    &devices,
                    false,
                ) + &extra_warning
            };
            let hint_clue = if !decoy {
                let named = incomplete_order_clue(p, &plans, drug_plan.is_some(), &devices, true) + &extra_warning;
                (named != clue).then_some(named)
            } else { None };
            let is_partial = !decoy && harmful(p) == 0
                && (!p.drugs.is_empty() || !p.devices.is_empty())
                && plans.iter().any(|plan| {
                    p.drugs.iter().all(|d| plan.drugs.contains(d))
                        && p.devices.iter().all(|d| devices.contains(d))
                });
            if is_partial {
                p.outcome = "partial".into();
                p.treatment_tier.clear();
                hint_result = hint_clue.map(|hint| format!("治疗不完整 · {hint}"));
                format!("治疗不完整 · {clue}")
            } else {
                self.stats.wrong_treatments += 1;
                self.tx_streak = 0;
                let forgive = matches!(self.difficulty.as_str(), "easy" | "normal")
                    && !p.first_wrong_tx_forgiven;
                p.treatment_tier.clear();
                p.complexity = (p.complexity - if forgive { 4 } else { 12 }).max(-100);
                if p.critical && p.countdown > 0 {
                    let cd = p.countdown;
                    p.countdown = cd.min((cd - if forgive { 5 } else { 20 }).max(5));
                }
                if forgive {
                    p.first_wrong_tx_forgiven = true;
                    p.outcome = "partial".into();
                    self.doctor.adjust(4, 0, -2, -2);
                    hint_result = hint_clue.map(|hint| format!("{hint}（首次调整提醒：病情尚未明显恶化，请按提示修正处方）"));
                    format!("{clue}（首次调整提醒：病情尚未明显恶化，请按提示修正处方）")
                } else {
                    p.outcome = "worsened".into();
                    p.severity = (p.severity + 1).min(5);
                    // 单纯选错仪器不能算错药，缺少联合方案的一部分也不能按错药处罚。
                    let wrong_drugs = plans
                        .iter()
                        .map(|plan| p.drugs.iter().filter(|d| !plan.drugs.contains(d)).count())
                        .min()
                        .unwrap_or(p.drugs.len());
                    self.doctor
                        .worsening(&mut self.coins, self.now, p, wrong_drugs, extra_devices);
                    hint_result = hint_clue.map(|hint| format!("治疗后病情加重 · {hint}"));
                    format!("治疗后病情加重 · {clue}")
                }
            }
        };
        if !p.drugs.is_empty() || !p.devices.is_empty() {
            p.settled_drugs = p.drugs.clone();
            p.settled_devices = p.devices.clone();
        }
        if let Some((extra, matched_no_drug)) = reward {
            self.reward_treatment(i, extra, matched_no_drug);
        }
        let p = &mut self.patients[i];
        p.devices.clear();
        p.drugs.clear();
        p.devices_confirmed = false;
        p.drugs_confirmed = false;
        if corrective {
            self.emit_clinical_feedback(i, ClinicalFeedbackKind::Treatment, result, hint_result, "change");
        } else {
            p.clear_feedback(ClinicalFeedbackKind::Treatment);
            p.clear_feedback(ClinicalFeedbackKind::Referral);
            self.emit("change", Some(i), result);
        }
    }

}
