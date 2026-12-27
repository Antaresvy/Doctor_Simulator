use super::*;

fn random_name(male: bool) -> String {
    let mut rng = rand::thread_rng();
    let surnames = "王李张刘陈杨黄赵周吴徐孙马朱胡郭何林高罗郑梁谢宋唐许韩冯邓曹彭曾肖田董袁潘于蒋蔡余杜叶程魏苏吕丁任卢";
    let given = if male {
        "伟 强 磊 军 勇 明 超 辉 建 文 华 平 宇 浩 凯 俊 杰 涛 鹏 飞 鑫 祥 瑞 博 泽 晨 阳 航 宁 志强 建国 海峰 永强 大伟 文博"
    } else {
        "芳 娜 敏 静 丽 艳 娟 霞 秀英 桂英 婷 雪 倩 琳 欣 颖 洁 璐 梓涵 雨萌 悦 雅 彤 琪 妍 佳 慧 晓丽 玉梅 爱玲 淑珍 文静"
    };
    let surname = surnames
        .chars()
        .nth(rng.gen_range(0..surnames.chars().count()))
        .unwrap();
    let names: Vec<_> = given.split_whitespace().collect();
    format!("{}{}", surname, names.choose(&mut rng).unwrap())
}

fn arrival_weight(case: &V, night: bool, easy: bool) -> f64 {
    let complexity = case["initialComplexity"].as_i64().unwrap_or(0);
    if case["critical"] == true {
        if night {
            8.
        } else {
            6.
        }
    } else if !easy && case["canBecomeCritical"] == true {
        if night {
            5.
        } else {
            4.
        }
    } else if complexity <= -60 || case["needsAdmission"] == true {
        if night {
            4.
        } else {
            3.
        }
    } else {
        1.
    }
}

fn arrival_totals(rows: impl Iterator<Item = &'static V>, night: bool) -> (f64, f64) {
    rows.fold((0., 0.), |(critical, other), c| {
        let weight = arrival_weight(c, night, false);
        if c["critical"] == true {
            (critical + weight, other)
        } else {
            (critical, other + weight)
        }
    })
}

fn normal_critical_scale(candidates: &[usize], night: bool) -> f64 {
    let (base_critical, base_other) = arrival_totals(
        cases().iter().filter(|c| c["expansionCategory"].is_null()),
        night,
    );
    let (critical, other) = arrival_totals(candidates.iter().map(|&i| &all_cases()[i]), night);
    if critical == 0. || base_other == 0. || other == 0. {
        return 1.;
    }
    // Keep adding urgent scenarios from increasing the chance of an immediate
    // critical arrival in Normal. Do not boost a pool below the legacy ratio.
    (base_critical * other / (base_other * critical)).clamp(f64::MIN_POSITIVE, 1.)
}

// Computed once per advance; inspect the template only when a critical period starts.
pub(super) struct CriticalWindows {
    base: i32,
    reviewed_joint: i32,
}
impl CriticalWindows {
    pub(super) fn for_case(&self, case: &V) -> i32 {
        if self.reviewed_joint > self.base
            && regimens::requires_review(case)
            && !case["wardPlan"].is_object()
            && !ids(case, "correctDeviceIds").is_empty()
            && regimens::has_medication_route(case)
        {
            self.reviewed_joint
        } else {
            self.base
        }
    }
}

impl Game {
    fn night(&self) -> bool {
        self.level % 2 == 0
    }
    pub(super) fn critical_windows(&self) -> CriticalWindows {
        let base = match self.difficulty.as_str() {
            "easy" => 90,
            "hard" => 55,
            "hell" => 40,
            _ => 70,
        };
        // Settlement is immediate on the second order. Cover the prerequisites and
        // the longer first order, plus five actual minutes rather than a scaled action.
        let reviewed_joint = self.minutes(5)
            + self.minutes(10)
            + self.minutes(5)
            + self.minutes(5).max(self.minutes(10))
            + 5;
        CriticalWindows {
            base,
            reviewed_joint,
        }
    }

    pub(crate) fn start_shift(&mut self) {
        self.open_shift(Vec::new());
    }

    pub(crate) fn continue_shift(&mut self) {
        // Normal handoff carries every eligible reassessment or in-progress surgery.
        // Retry and a fresh start still call start_shift and carry nothing.
        let handoff = self
            .patients
            .iter()
            .filter(|p| p.data()["department"] == self.department && p.can_carry())
            .cloned()
            .collect();
        self.open_shift(handoff);
    }

    fn open_shift(&mut self, handoff: Vec<Patient>) {
        // An abandoned shift with no successful treatment keeps its paid
        // exam count across retries, including starts from the main menu.
        if (self.phase == "handoff" && !self.early) || self.stats.correct_treatments > 0 {
            self.paid_physicals = 0;
        }
        self.physical_count = 0;
        self.phase = "game".into();
        (self.now, self.end) = if self.night() {
            (1020, 1920)
        } else {
            (480, 1020)
        };
        self.stats = Stats::default();
        self.rest_minutes = 0;
        // 按 1 周 = 7 班（第 1、8 班开始）重置医生四项数值；过劳失败后重试也重置以避免死循环。
        if self.level <= 1 || (self.level - 1) % 7 == 0 || self.doctor.exhausted() {
            self.doctor = doctor::Doctor::default();
        } else {
            self.doctor.clear_ledger();
        }
        self.rating = 100;
        self.rating_clamp_offset = 0;
        self.score = 0;
        self.stars = 0;
        self.overtime = false;
        self.overtime_settled = false;
        self.exam_overtime = false;
        self.early = false;
        self.notices.clear();
        self.notice_log.clear();
        self.diag_streak = 0;
        self.tx_streak = 0;
        self.last_feedback_events.clear();
        self.next_notice_id = 0;
        self.patients.clear();
        // 每班只抽一次，读档或频繁操作不会提高危重概率；夜班危重概率高于白班。
        let critical_chance = if self.night() { 0.55 } else { 0.35 };
        self.critical_enabled = self.department != "psychiatry"
            || (!self.easy() && rand::thread_rng().gen_bool(critical_chance));
        let count = if self.night() || self.difficulty_percent() > 100 {
            3
        } else {
            2
        };
        for mut p in handoff {
            // Shift counters reset, but leave the patient's clinical history
            // and completed visit's credit intact.
            p.prior_shift_correct_diagnosis |= p.correct == Some(true);
            p.current_shift_diagnosis = None;
            p.shift_wrong_surgeries = 0;
            let surgery_handoff = p.surgery_until > 0 && !p.surgery_id.is_empty();
            p.critical_handoff = (surgery_handoff && p.critical).then(|| CriticalHandoff {
                from_level: self.level - 1,
                surgery_id: p.surgery_id.clone(),
            });
            if !surgery_handoff {
                // 首诊和监护已结算，保留回报与访谈，不再占用新班危重名额。
                p.carried = true;
                p.prior_success = true;
                p.critical = false;
                p.countdown = 0;
            } else {
                // finish() stores the remaining duration, not the previous shift's
                // absolute timestamp. Rebase it onto this shift's clinical clock.
                p.surgery_until = self.now.saturating_add(p.surgery_until);
                if p.surgery_preparing {
                    p.surgery_prep_until = self.now.saturating_add(p.surgery_prep_until);
                }
                // An unresolved operation is not itself a completed first treatment.
                p.prior_success |= p.first_treatment_credit.is_some() || p.outcome == "improved";
                p.carried |= p.prior_success;
            }
            for order in &mut p.pending_exams { order.due_at = self.now.saturating_add(order.due_at); }
            if p.ward_plan_due_at > 0 { p.ward_plan_due_at = self.now.saturating_add(p.ward_plan_due_at); }
            p.spawn = self.now;
            p.exam_followthrough = false;
            p.exam_returning = false;
            p.referral_returning = false;
            p.return_queue_due = None;
            self.place(p, true, false);
            self.emit(
                "change",
                Some(self.patients.len() - 1),
                if surgery_handoff {
                    "上班手术交接 · 继续术中流程".into()
                } else {
                    "上班留观交接 · 继续复评".into()
                },
            );
        }
        if self.pressure_shift() {
            for _ in self.occupied_critical_slots()..2 { self.critical_arrival(); }
        }
        // Reserve one existing opening slot for a campaign's scripted case.
        if self.mode == "campaign" {
            let opener = all_cases().iter().position(|case| {
                case["department"] == self.department
                    && case["campaignOpeningLevel"].as_i64() == Some(i64::from(self.level))
            });
            if let Some(index) = opener {
                self.spawn(index);
            }
        }
        for _ in self.patients.len()..count {
            self.arrival();
        }
        self.schedule_arrival();
    }

    fn schedule_arrival(&mut self) {
        let delay = rand::thread_rng().gen_range(40.0_f64..70.0).round() as i32;
        let due = self.now + delay;
        self.next_arrival = if !self.night() && (720..810).contains(&due) {
            810
        } else {
            due
        };
    }

    fn occupied_critical_slots(&self) -> usize {
        self.patients
            .iter()
            .filter(|p| p.occupies_critical_slot())
            .count()
    }

    fn remaining_critical_slots(&self) -> Option<usize> {
        self.critical_capacity()
            .map(|cap| cap.saturating_sub(self.occupied_critical_slots()))
    }

    fn critical_slot_free(&self) -> bool {
        self.remaining_critical_slots() != Some(0)
    }

    fn pressure_shift(&self) -> bool {
        self.department != "psychiatry"
            && (self.difficulty == "hell" || (self.mode == "campaign" && self.level == 8))
    }

    fn critical_arrival(&mut self) {
        let pool: Vec<_> = all_cases()
            .iter()
            .enumerate()
            .filter(|(_, c)| c["department"] == self.department && c["critical"] == true)
            .map(|(i, _)| i)
            .collect();
        let fresh: Vec<_> = pool
            .iter()
            .copied()
            .filter(|i| !self.patients.iter().any(|p| p.case == *i))
            .collect();
        let candidates = if fresh.is_empty() { &pool } else { &fresh };
        if let Some(&index) = candidates.choose(&mut rand::thread_rng()) {
            self.spawn(index);
        }
    }

    fn arrival(&mut self) {
        let allow_critical = self.critical_slot_free();
        let mut pool: Vec<_> = all_cases()
            .iter()
            .enumerate()
            .filter(|(_, c)| {
                c["department"] == self.department && (allow_critical || c["critical"] != true)
            })
            .map(|(i, _)| i)
            .collect();
        // A small specialty may exhaust its templates before handoff. Cycle
        // through the least-used ones; spawn assigns a distinct variant ID.
        let seen = |index: usize| self.patients.iter().filter(|p| p.case == index).count();
        let minimum = if self.department == "psychiatry" {
            0
        } else {
            pool.iter().map(|&i| seen(i)).min().unwrap_or(0)
        };
        pool.retain(|&i| seen(i) == minimum);
        if self.department != "psychiatry" {
            if let Some(&index) = pool.choose(&mut rand::thread_rng()) {
                self.spawn(index);
            }
            return;
        }
        // 跨班优先避开近期已出现过的病例模板，防止连续两班抽到高度重复的病例。
        let fresh: Vec<_> = pool
            .iter()
            .copied()
            .filter(|i| !self.recent_cases.contains(i))
            .collect();
        let candidates = if fresh.is_empty() { &pool } else { &fresh };
        let night = self.night();
        let easy = self.easy();
        let mut rng = rand::thread_rng();
        let critical_scale = if self.difficulty == "normal" && allow_critical {
            normal_critical_scale(candidates, night)
        } else {
            1.
        };
        let picked = candidates
            .choose_weighted(&mut rng, |&i| {
                let c = &all_cases()[i];
                let weight = arrival_weight(c, night, easy);
                if c["critical"] == true {
                    weight * critical_scale
                } else {
                    weight
                }
            })
            .ok()
            .copied()
            .or_else(|| candidates.choose(&mut rng).copied());
        if let Some(index) = picked {
            self.spawn(index);
        }
    }

    pub(crate) fn spawn(&mut self, index: usize) {
        let c = &all_cases()[index];
        let complexity = c["initialComplexity"].as_i64().unwrap() as i32;
        let interval = c["deteriorationInterval"].as_f64().unwrap_or(50.);
        let critical = c["critical"] == true && self.critical_slot_free();
        let needs_admission = c["needsAdmission"] == true;
        let lo = c["ageRange"][0].as_i64().unwrap() as i32;
        let hi = c["ageRange"][1].as_i64().unwrap() as i32;
        // 通知按姓名关联患者，避免同一班内两名患者重名。
        let mut name = c["fixedName"]
            .as_str()
            .filter(|name| !name.trim().is_empty())
            .map(str::to_owned)
            .unwrap_or_else(|| random_name(c["sex"] == "male"));
        if self.patients.iter().any(|p| p.name == name) {
            name.push_str(&format!("（{}）", self.patients.len() + 1));
        }
        let p = Patient {
            case: index,
            variant: self.patients.iter().filter(|p| p.case == index).count() as i32,
            name,
            // 病历首句明确写出年龄时，避免随机档案与病历冲突。
            age: c["medicalRecord"]
                .as_str()
                .and_then(|s| s.trim_start_matches("患者").split_once('岁'))
                .and_then(|(age, _)| age.trim().parse().ok())
                .unwrap_or_else(|| rand::thread_rng().gen_range(lo..=hi)),
            visit: self.now,
            spawn: self.now,
            complexity,
            severity: tier(complexity),
            critical,
            needs_admission,
            face: c["initialFace"].as_str().unwrap_or("F0").into(),
            countdown: if critical {
                self.critical_windows().for_case(c)
            } else {
                0
            },
            deterioration: interval,
            progression: if c["canBecomeCritical"] == true {
                (interval * 0.8).max(20.)
            } else {
                0.
            },
            ..Patient::default()
        };
        let classic = self.department != "psychiatry";
        let ward = classic && (self.night() || critical || needs_admission);
        self.place(p, ward, classic && self.night());
    }

    fn place(&mut self, mut p: Patient, ward: bool, fallback: bool) {
        p.slot = self.free_slot(ward, fallback).unwrap_or_default();
        let waiting = p.slot.is_empty();
        p.status = if waiting { "waiting" } else { "active" }.into();
        let chief = p.data()["chiefComplaint"]
            .as_str()
            .unwrap_or("")
            .trim()
            .trim_matches(&['「', '」'][..]);
        let preview: String = if chief.chars().count() > 20 {
            format!("{}…", chief.chars().take(20).collect::<String>())
        } else if !chief.is_empty() {
            chief.to_owned()
        } else {
            "待接诊".into()
        };
        let is_followup = p.name.contains("（复诊）");
        let text = format!(
            "{}{}{}",
            preview,
            if p.variant > 0 { "（变体）" } else { "" },
            if waiting { "（候诊）" } else { "" }
        );
        let case_idx = p.case;
        self.patients.push(p);
        let idx = self.patients.len() - 1;
        if !is_followup {
            self.recent_cases.retain(|&c| c != case_idx);
            self.recent_cases.push(case_idx);
            if self.recent_cases.len() > 28 {
                let drop = self.recent_cases.len() - 28;
                self.recent_cases.drain(0..drop);
            }
        }
        self.emit(
            if is_followup { "followup" } else { "admit" },
            Some(idx),
            text,
        );
    }

    pub(crate) fn outpatient_capacity(&self) -> i32 {
        match (self.department.as_str(), self.night()) {
            ("psychiatry", false) => 9,
            ("psychiatry", true) => 4,
            (_, false) => 6,
            (_, true) => 2,
        }
    }

    fn free_slot_of_type_except(&self, ward: bool, leaving: Option<usize>) -> Option<String> {
        let (kind, n) = if ward { ("wd", 6) } else { ("op", self.outpatient_capacity()) };
        (1..=n).map(|i| format!("{kind}-{i:02}")).find(|key| {
            !self.patients.iter().enumerate().any(|(i,p)| Some(i) != leaving && p.status == "active" && p.slot == *key)
        })
    }

    fn free_slot_except(&self, prefer_ward: bool, fallback: bool, leaving: Option<usize>) -> Option<String> {
        self.free_slot_of_type_except(prefer_ward, leaving).or_else(|| {
            let may_switch = if prefer_ward { fallback } else { self.department != "psychiatry" };
            if may_switch { self.free_slot_of_type_except(!prefer_ward, leaving) } else { None }
        })
    }

    pub(crate) fn free_slot(&self, prefer_ward: bool, fallback: bool) -> Option<String> {
        self.free_slot_except(prefer_ward, fallback, None)
    }

    // An occupied bed may be released after the rescue cap only to admit a
    // currently blocked, eligible return. Both checks use the actual placement rules.
    pub(super) fn unblocks_followthrough(&self, i: usize) -> bool {
        let slot = self.patients[i].slot.as_str();
        self.patients.iter().any(|p|
            p.status == "waiting" && p.exam_followthrough && p.is_returning()
            && self.available_waiting_slot(p).is_none()
            && self.waiting_slot_except(p, Some(i)).as_deref() == Some(slot))
    }

    fn available_waiting_slot(&self, p: &Patient) -> Option<String> {
        self.waiting_slot_except(p, None)
    }

    fn waiting_slot_except(&self, p: &Patient, leaving: Option<usize>) -> Option<String> {
        if self.exam_overtime && !p.exam_followthrough { return None; }
        if p.surgery_until > 0 || p.carried { return self.free_slot_of_type_except(true, leaving); }
        if p.referral_returning { return self.free_slot_of_type_except(p.exam_from_ward, leaving); }
        let classic_night = self.department != "psychiatry" && self.night();
        let ward = if p.exam_returning {
            p.exam_from_ward
        } else {
            self.department != "psychiatry" && (self.night() || p.critical || p.needs_admission)
        };
        self.free_slot_except(ward, classic_night, leaving)
    }

    // The queue claims a newly freed bed, returns first, before the action charges any time.
    pub(super) fn assign_available_waiters(&mut self) -> bool {
        if self.phase == "game" && self.patients.iter().any(|p| {
            p.status == "waiting" && self.available_waiting_slot(p).is_some()
        }) {
            self.assign_waiting();
            true
        } else {
            false
        }
    }

    pub(crate) fn assign_waiting(&mut self) {
        // Returning from an off-bed service continues the original visit.
        let mut queue: Vec<_> = self
            .patients
            .iter()
            .enumerate()
            .filter(|(_, p)| p.status == "waiting")
            .map(|(i, p)| (!p.is_returning(), p.return_queue_due.unwrap_or(p.spawn), i))
            .collect();
        queue.sort_unstable();
        for (_, _, i) in queue {
            if let Some(slot) = self.available_waiting_slot(&self.patients[i]) {
                let p = &mut self.patients[i];
                p.slot = slot;
                p.status = "active".into();
                let done = std::mem::take(&mut p.exam_batch_done);
                let prefix = if done.is_empty() {
                    String::new()
                } else {
                    format!("检查结果已回报：{}，", done.join("、"))
                };
                let notice = if p.referral_returning {
                    Some(("referral", "转介结果已回，已返回续诊".into()))
                } else if p.exam_returning {
                    (!done.is_empty()).then(|| ("lab", format!("{prefix}已返回续诊")))
                } else {
                    Some(("admit", "已入格".into()))
                };
                p.exam_returning = false;
                p.referral_returning = false;
                p.return_queue_due = None;
                if let Some((kind, event)) = notice {
                    self.emit(kind, Some(i), event);
                }
            }
        }
    }

    fn process_events(&mut self, end: i32, standby: bool, work: bool, interrupt_on_event: bool) {
        enum Event {
            Handoff,
            Arrival,
            SurgeryReady(usize),
            Surgery(usize),
            WardPlan(usize),
            Exams(usize),
            Referral(usize),
            Followup(usize),
            Monitor(usize),
            PressureCheckpoint,
        }
        let start = self.now;
        let work_from = work.then_some(start);
        // 一次操作可能跨过多个事件。按各自时点落床，之后只扣患者实际入场后的时间。
        let mut events = vec![];
        if end >= self.end {
            // Register patients actually still pending at handoff (including a
            // report due exactly then), before allowing same-time arrivals/results.
            events.push((self.end.max(start), Event::Handoff));
        }
        if self.next_arrival > 0 && self.next_arrival <= end {
            events.push((self.next_arrival, Event::Arrival));
        }
        for (i, p) in self.patients.iter().enumerate() {
            let times: std::collections::BTreeSet<_> = p
                .pending_exams
                .iter()
                .map(|exam| exam.due_at)
                .filter(|&at| at <= end)
                .collect();
            events.extend(times.into_iter().map(|at| (at, Event::Exams(i))));
            if let Some(pending) = p.pending_referral.as_ref().filter(|r| r.due_at <= end) {
                events.push((pending.due_at, Event::Referral(i)));
            }
            if p.ward_plan_due_at > 0 && p.ward_plan_due_at <= end {
                events.push((p.ward_plan_due_at, Event::WardPlan(i)));
            }
            if p.surgery_preparing && p.surgery_prep_until > 0 && p.surgery_prep_until <= end {
                events.push((p.surgery_prep_until, Event::SurgeryReady(i)));
            } else if !p.surgery_preparing && p.surgery_until > 0 && p.surgery_until <= end {
                events.push((p.surgery_until, Event::Surgery(i)));
            }
            if p.status == "discharged" && !p.followup_done && p.followup > 0 && p.followup <= end {
                events.push((p.followup, Event::Followup(i)));
            }
            if p.status == "discharged" && p.monitor["active"] == true {
                // Assess once per action, but not later than the end of this
                // monitor's window: a deferred follow-up may start right then.
                let window = p.monitor["windowMinutes"].as_i64().unwrap_or(0).max(0);
                let discharged = p.monitor["dischargedAt"].as_i64().unwrap_or(i64::from(start));
                let at = discharged.saturating_add(window).max(i64::from(start));
                events.push((at.min(i64::from(end)) as i32, Event::Monitor(i)));
            }
        }
        let checkpoint = if self.night() { 1380 } else { 696 };
        if self.pressure_shift() && start < checkpoint && checkpoint <= end && checkpoint < self.end
        {
            events.push((checkpoint, Event::PressureCheckpoint));
        }
        events.sort_by_key(|e| e.0);
        let mut events = std::collections::VecDeque::from(events);
        let enqueue = |events: &mut std::collections::VecDeque<(i32, Event)>, at, event| {
            if at <= end {
                let index = events.partition_point(|(due, _)| *due <= at);
                events.insert(index, (at, event));
            }
        };
        // A completed resting minute is elapsed time, not a business event.
        // It settles even when the patient's deadline makes this boundary terminal.
        let advance = |game: &mut Game, to| {
            if standby {
                game.advance_elapsed_minutes(to, None, Some(start), interrupt_on_event)
            } else {
                game.advance_patients_to_inner(to, work_from, interrupt_on_event)
            }
        };
        let priority = |event: &Event| match event {
            Event::Handoff => 0,
            Event::Exams(_) | Event::Referral(_) => 1,
            _ => 2,
        };
        let mut interrupted = false;
        while let Some(&(due, _)) = events.front() {
            // Advance to the next clock boundary exactly once. Overdue tasks
            // belong to this same boundary, not a rewound clock.
            let at = due.max(self.now);
            if !interrupted {
                interrupted = advance(self, at);
            }
            if self.phase != "game" {
                return;
            }
            if interrupted && at > self.now {
                self.assign_available_waiters();
                // The shortened wait still ages discharge monitors to now, not
                // to the abandoned synthetic end-of-action event.
                if !self.exam_overtime {
                    for (_, event) in events {
                        if let Event::Monitor(i) = event {
                            self.sync_monitor_to_clock(i);
                            self.try_followup(i);
                        }
                    }
                }
                break;
            }

            // Completing the last exam/referral does not place the patient yet.
            // Gather *all* same-minute returns before assigning the freed beds,
            // then allow walk-ins, followups, and other events to proceed.
            let mut boundary = Vec::new();
            while events.front().is_some_and(|(due, _)| *due <= self.now) {
                boundary.push(events.pop_front().unwrap());
            }
            boundary.sort_by_key(|(due, event)| (priority(event), *due));
            let mut returning = Vec::new();
            let mut assigned = false;
            for (due, event) in boundary {
                if priority(&event) == 2 && !assigned {
                    self.assign_boundary_waiters(&returning);
                    assigned = true;
                }
                match event {
                    Event::Handoff => {
                        self.register_exam_followthrough();
                        if !standby && !self.overtime_settled && self.rescuing() {
                            self.overtime = true;
                        }
                    }
                    Event::Arrival => {
                        self.next_arrival = 0;
                        if !self.overtime && at < self.end {
                            let count = self.patients.len();
                            self.arrival();
                            interrupted |= interrupt_on_event && self.patients.len() > count;
                            if !self.exam_overtime {
                                self.schedule_arrival();
                                enqueue(&mut events, self.next_arrival, Event::Arrival);
                            }
                        }
                    }
                    Event::SurgeryReady(i) => {
                        let p = &mut self.patients[i];
                        if p.surgery_preparing && matches!(p.status.as_str(),"active" | "waiting") {
                            let duration = (p.surgery_until - p.surgery_prep_until).max(1);
                            p.surgery_preparing = false;
                            p.surgery_prep_until = 0;
                            p.surgery_until = self.now.saturating_add(duration);
                            enqueue(&mut events, p.surgery_until, Event::Surgery(i));
                            self.emit("surgery_sched", Some(i), format!("术前准备完成 · 预计 {duration} 分钟后回床"));
                            interrupted |= interrupt_on_event;
                        }
                    }
                    Event::Surgery(i) => {
                        let pending = matches!(self.patients[i].status.as_str(),"active" | "waiting") && self.patients[i].surgery_until > 0;
                        self.settle_surgery(i);
                        interrupted |= interrupt_on_event && pending;
                    }
                    Event::WardPlan(i) => {
                        let pending = self.patients[i].status == "active" && self.patients[i].ward_plan_due_at > 0;
                        self.settle_ward_plan(i);
                        interrupted |= interrupt_on_event && pending;
                    }
                    Event::Exams(i) => {
                        let examining = self.patients[i].status == "examining";
                        self.settle_exams(i, due);
                        let p = &self.patients[i];
                        let finished = examining && p.pending_exams.is_empty()
                            && matches!(p.status.as_str(), "active" | "waiting");
                        if finished { returning.push(i); }
                        interrupted |= interrupt_on_event && finished;
                    }
                    Event::Referral(i) => {
                        let referring = self.patients[i].status == "referring" && self.patients[i].pending_referral.is_some();
                        self.settle_referral(i);
                        let p = &self.patients[i];
                        let finished = referring && matches!(p.status.as_str(), "active" | "waiting");
                        if finished { returning.push(i); }
                        interrupted |= interrupt_on_event && finished;
                    }
                    Event::Followup(i) => {
                        let count = self.patients.len();
                        self.try_followup(i);
                        interrupted |= interrupt_on_event && self.patients.len() > count;
                    }
                    Event::Monitor(i) if !self.exam_overtime => {
                        let count = self.patients.len();
                        let discharged = self.patients[i].status == "discharged";
                        self.sync_monitor_to_clock(i);
                        self.try_followup(i);
                        interrupted |= interrupt_on_event && (self.patients.len() > count
                            || (discharged && matches!(self.patients[i].status.as_str(), "active" | "waiting")));
                    }
                    Event::Monitor(_) => {}
                    Event::PressureCheckpoint => {
                        if self.occupied_critical_slots() < 2 {
                            let count = self.patients.len();
                            self.critical_arrival();
                            interrupted |= interrupt_on_event && self.patients.len() > count;
                        }
                    }
                }
            }
            if !assigned { self.assign_boundary_waiters(&returning); }
        }
        if !interrupted {
            interrupted = advance(self, end);
            self.assign_available_waiters();
        }
        if interrupted && self.phase == "game" {
            self.notify(format!("等待结束：已等待 {} 分钟，有新的接诊事件", self.now - start));
        }

    }

    fn assign_boundary_waiters(&mut self, returning: &[usize]) {
        self.assign_available_waiters();
        for &i in returning {
            if self.patients[i].status != "waiting" { continue; }
            if self.patients[i].referral_returning {
                self.emit("referral", Some(i), "转介结果已回，等候空位续诊".into());
            } else if self.patients[i].exam_returning {
                let done = std::mem::take(&mut self.patients[i].exam_batch_done);
                let msg = if done.is_empty() {
                    "检查已全部完成，等候空位续诊".into()
                } else {
                    format!("检查结果已回报：{}，等候空位续诊", done.join("、"))
                };
                self.emit("lab", Some(i), msg);
            }
        }
    }

    fn try_followup(&mut self, i: usize) {
        let p = &self.patients[i];
        if p.status != "discharged" || p.followup_done || p.followup <= 0 || p.followup > self.now {
            return;
        }
        if self.overtime || self.now >= self.end {
            self.patients[i].followup_done = true;
        } else if p.monitor["active"] != true {
            self.followup(i, self.now);
        }
    }

    fn followup(&mut self, i: usize, at: i32) {
        let allow_critical = self.critical_slot_free();
        let windows = self.critical_windows();
        let p = &mut self.patients[i];
        p.followup_done = true;
        if p.monitor["triggered"] == true {
            return;
        }
        let ward = p.critical
            || p.severity >= 3
            || matches!(p.face.as_str(), "F3" | "F4" | "F5" | "F6" | "F7");
        let critical = allow_critical && (p.critical || p.severity >= 5);
        let mut prior_exams = p.prior_exams.clone();
        for id in p.exams.iter().filter_map(|e| e["id"].as_str()) {
            if is_recommended_exam(p.data(), id) && !prior_exams.iter().any(|done| done == id) {
                prior_exams.push(id.to_owned());
            }
        }
        let visit = Patient {
            prior_exams,
            diag_rewarded: p.diag_rewarded,
            first_wrong_tx_forgiven: p.first_wrong_tx_forgiven,
            prior_success: p.prior_success || p.outcome == "improved" || p.first_treatment_credit.is_some(),
            case: p.case,
            name: format!("{}（复诊）", p.name),
            age: p.age,
            visit: at,
            spawn: at,
            face: p.face.clone(),
            complexity: p.complexity,
            severity: p.severity.max(2),
            needs_admission: ward,
            critical,
            deterioration: 50.,
            progression: (p.data()["deteriorationInterval"].as_f64().unwrap_or(50.) * 0.8).max(20.),
            countdown: if critical {
                windows.for_case(p.data())
            } else {
                0
            },
            ..Patient::default()
        };
        self.place(visit, false, false);
    }

    fn sync_monitor_to_clock(&mut self, i: usize) {
        let m = &self.patients[i].monitor;
        let discharge = m["dischargedAt"].as_i64().unwrap_or(i64::from(self.now)) as i32;
        let accounted = m["elapsedMinutes"].as_i64().unwrap_or(0).max(0) as i32;
        self.tick_discharged(i, self.now.saturating_sub(discharge).saturating_sub(accounted));
    }

    pub(crate) fn tick_discharged(&mut self, i: usize, delta: i32) {
        let p = &self.patients[i];
        if p.status != "discharged" || p.monitor["active"] != true {
            return;
        }
        let discharged = p.monitor["dischargedAt"]
            .as_i64()
            .unwrap_or(self.now as i64) as i32;
        let elapsed = delta.min(self.now - discharged);
        if elapsed <= 0 || !self.monitor_triggered(i, elapsed) {
            return;
        }
        // 本次离院监测与复诊共用同一患者记录。触发返院时只重置床位、计时和病情。
        let allow_critical = self.critical_slot_free();
        let slot = self.free_slot(false, false);
        let windows = self.critical_windows();
        let p = &mut self.patients[i];
        let m = &p.monitor;
        let base = m["baselineComplexity"]
            .as_i64()
            .unwrap_or(p.complexity as i64) as i32;
        let current = m["currentComplexity"]
            .as_i64()
            .unwrap_or((base - 10) as i64) as i32;
        p.complexity = current.min(base - 4).max(-100);
        p.severity = tier(p.complexity).max(m["currentSeverityTier"].as_i64().unwrap_or(0) as i32);
        let current_critical = m["currentCritical"] == true;
        p.reopen_credited_treatment();
        // A completed or failed referral from an earlier visit is history,
        // not a pending assessment for this new return.
        p.referral.clear();
        // The completed visit's orders remain in its discharge report. Start a
        // fresh submission on the same chart without inheriting those orders.
        p.settled_drugs.clear();
        p.settled_devices.clear();
        p.drugs.clear();
        p.devices.clear();
        p.drugs_confirmed = false;
        p.devices_confirmed = false;
        if p.data()["wardPlan"].is_object() && p.first_treatment_credit.is_none() {
            // The return is a new treatment attempt. Keep the previous discharge report,
            // but do not let an old plan lock or score the new round.
            p.outcome.clear();
            p.ward_plan_result = V::Null;
            p.settled_score = 0;
        } else if p.first_treatment_credit.is_none()
            && p.treatment_tier != "monitoring_interrupted"
            && matches!(p.outcome.as_str(), "partial" | "worsened")
        {
            // Old incomplete orders have been cleared for this returned visit.
            // Keep their discharge report, not a stale current-treatment hint.
            p.outcome.clear();
            p.treatment_tier.clear();
            p.settled_score = 0;
        }
        p.stabilized = false;
        // This is a new return episode: it must qualify under the current shift's gate.
        p.critical_handoff = None;
        p.critical = allow_critical && (current_critical || p.severity >= 5);
        p.countdown = 0;
        if p.critical {
            p.critical_rescue_extension_used = false;
            p.critical_rescue_extension_minutes = 0;
            p.countdown = windows.for_case(p.data());
        } else {
            p.unstable = true;
        }
        let faces = &p.data()["faceProgression"];
        p.face = faces[usize::from(p.severity < 4)]
            .as_str()
            .or(faces[0].as_str())
            .map(str::to_owned)
            .unwrap_or_else(|| format!("F{}", p.severity));
        p.status = if slot.is_some() { "active" } else { "waiting" }.into();
        p.clinical_feedback = None;
        p.slot = slot.unwrap_or_default();
        p.followup_done = true;
        p.followup = 0;
        p.returns += 1;
        p.spawn = self.now;
        p.wait = 0;
        p.deterioration = if p.critical { 35. } else { 45. };
        self.stats.returns += 1;
        let message = format!(
            "病情恶化返院 · 基础分 -50（复杂度 {} → {}）",
            base, p.complexity
        );
        self.emit("return_urgent", Some(i), message);
    }

    // Old saves can contain a live, already expired critical period. Resolve
    // it at the current clock boundary before a clinical action can settle it.
    pub(super) fn expire_current_critical_deadlines(&mut self) -> bool {
        if self.phase != "game" {
            return false;
        }
        let mut expired = false;
        for i in 0..self.patients.len() {
            let p = &mut self.patients[i];
            if !matches!(p.status.as_str(), "active" | "waiting" | "examining" | "referring")
                || (p.surgery_until > 0 && !p.surgery_preparing)
                || !p.critical || p.stabilized || p.countdown > 0
            {
                continue;
            }
            p.status = "deceased".into();
            p.countdown = 0;
            p.clear_pending_after_death();
            self.stats.deaths += 1;
            if self.mode == "endless" {
                self.endless_deaths += 1;
            }
            expired = true;
            self.emit("change", Some(i), "不幸去世".into());
        }
        if expired {
            if (self.mode == "endless" && self.endless_deaths >= 3)
                || (self.mode != "endless" && self.stats.deaths >= 2)
            {
                self.phase = "fail".into();
            }
            self.refresh_rating();
        }
        expired
    }

    // The clinical clock runs in actual game minutes. A minute finishes before
    // any results due on its boundary. Surgery and newly opened critical windows
    // therefore never inherit time that elapsed in the preceding state.
    #[cfg(test)]
    fn advance_patients_to(&mut self, end: i32, work_from: Option<i32>) {
        self.advance_patients_to_inner(end, work_from, false);
        self.assign_available_waiters();
    }

    // Stop only after completing the minute for every patient. A result or
    // arrival later than that time must not be dispatched early by the caller.
    fn advance_patients_to_inner(&mut self, end: i32, work_from: Option<i32>, interrupt: bool) -> bool {
        self.advance_elapsed_minutes(end, work_from, None, interrupt)
    }

    fn advance_elapsed_minutes(&mut self, end: i32, work_from: Option<i32>, rest_from: Option<i32>, interrupt: bool) -> bool {
        let rate = match self.difficulty.as_str() {
            "easy" => 0.5,
            "hard" => 1.5,
            "hell" => 2.0,
            _ => 1.0,
        };
        let windows = self.critical_windows();
        let night = self.night();
        while self.now < end {
            self.now += 1;
            if rest_from.is_some_and(|start| (self.now - start + self.rest_minutes).rem_euclid(5) == 0) {
                self.doctor.elapse(5, doctor::Activity::Standby);
            }
            if let Some(start) = work_from {
                // Complete each work unit once across the entire action, even
                // across report boundaries. No cost for time after a failure.
                let elapsed = self.now - start;
                if elapsed % 5 == 0 {
                    self.doctor.elapse(5, doctor::Activity::Work);
                }
                if night && elapsed % 10 == 0 {
                    self.doctor.night_fatigue(10);
                }
            }
            // Capacity for this elapsed minute is shared in patient order. A death
            // frees a place for the next minute, not retroactively for this one.
            let mut free = self.remaining_critical_slots();
            let mut freed_bed = false;
            let mut newly_critical = false;
            let mut critical_warning = false;
            for i in 0..self.patients.len() {
                let p = &mut self.patients[i];
                if self.now <= p.spawn {
                    continue;
                }
                let queue_clock_only = p.status == "waiting" && !p.referral_returning && !p.surgery_preparing;
                if p.status == "waiting" {
                    p.wait += 1;
                } else if !matches!(p.status.as_str(), "active" | "examining" | "referring") {
                    continue;
                }
                if p.surgery_until != 0 && !p.surgery_preparing {
                    continue;
                }
                let was_critical = p.critical;
                let old_countdown = p.countdown;
                let mut messages = Vec::new();
                if queue_clock_only {
                    // Ordinary and exam-return queues keep an existing critical clock,
                    // but do not start a new disease progression before admission.
                    if was_critical && !p.stabilized { p.tick_countdown(&mut messages); }
                } else {
                    p.progress_minute(rate, &windows, free != Some(0), &mut messages);
                }
                if !was_critical && p.critical {
                    newly_critical = true;
                    if let Some(slots) = &mut free {
                        *slots -= 1;
                    }
                }
                if was_critical && !p.stabilized && old_countdown > 20 && p.countdown <= 20 {
                    critical_warning = true;
                }
                if p.status == "deceased" {
                    p.clear_pending_after_death();
                    self.stats.deaths += 1;
                    if self.mode == "endless" {
                        self.endless_deaths += 1;
                    }
                    freed_bed = true;
                }
                for msg in messages {
                    self.emit("change", Some(i), msg);
                }
            }
            if (self.mode == "endless" && self.endless_deaths >= 3)
                || (self.mode != "endless" && self.stats.deaths >= 2)
            {
                self.phase = "fail".into();
                return false;
            }
            if self.check_stress() {
                return false;
            }
            if freed_bed && self.now < end {
                self.assign_waiting();
            }
            if interrupt && (newly_critical || critical_warning || freed_bed) {
                return true;
            }
        }
        false
    }

    // The random chance to leave is per action. Waiting minutes are tracked
    // on the clinical timeline so a mid-action bed transfer does not backdate care.
    fn finish_patient_action(&mut self) {
        for i in 0..self.patients.len() {
            let p = &mut self.patients[i];
            if p.status == "waiting"
                && p.wait > 30
                && !p.is_returning()
                && !p.critical
                && p.severity < 3
                && rand::thread_rng().gen_bool(0.18)
            {
                p.status = "left".into();
                p.pending_exams.clear();
                self.stats.left += 1;
                self.emit("change", Some(i), "候诊超时离院".into());
            }
        }
        self.assign_waiting();
    }

    fn rescuing(&self) -> bool {
        self.patients
            .iter()
            .any(|p| p.status == "active" && p.critical && !p.stabilized && p.surgery_until == 0)
    }

    pub(super) fn register_exam_followthrough(&mut self) {
        if self.phase != "game" || self.now < self.end {
            return;
        }
        let mut count = 0;
        for p in &mut self.patients {
            if !p.exam_followthrough && p.awaits_followthrough() {
                p.exam_followthrough = true;
                count += 1;
            }
        }
        if count > 0 {
            self.exam_overtime = true;
            if self.next_arrival >= self.end {
                self.next_arrival = 0;
            }
            self.notify(format!(
                "延时接诊：等待 {count} 位患者完成检查、转介或留观处置，不再接收新患者"
            ));
        }
    }

    // 两种加班各自独立结算：
    // - 检查延时结束不中断仍在进行的抢救；
    // - 抢救达到 60 分钟上限或无可操作患者时照常结算，但不踢走仍在续诊的检查患者。
    pub(crate) fn finish_empty_overtime(&mut self) {
        if self.phase != "game" {
            return;
        }
        // Reconcile in-flight work before deciding the last visit has ended.
        self.register_exam_followthrough();
        if self.exam_overtime {
            self.assign_waiting();
            if !self.patients.iter().any(|p| {
                p.exam_followthrough
                    && matches!(p.status.as_str(), "examining" | "referring" | "waiting" | "active")
            }) {
                self.exam_overtime = false;
            }
        }
        if self.overtime {
            self.assign_waiting();
            let capped = self.now >= self.end + 60;
            // An occupied operating room is still unfinished care; a temporarily
            // unavailable patient is not a reason to settle the operation early.
            let no_operable = !self.patients.iter().any(|p| p.status == "active" || p.surgery_until > 0);
            if capped || no_operable {
                if capped
                    && !self.overtime_settled
                    && self
                        .patients
                        .iter()
                        .any(|p| p.status == "active" && p.critical && !p.stabilized)
                {
                    self.stats.unstable_prognosis += 1;
                    self.refresh_rating();
                }
                self.overtime = false;
                self.overtime_settled = true;
                if self.exam_overtime {
                    self.notify("抢救加班已结算，继续等待返诊患者完成接诊".into());
                }
            }
        }
        if self.now >= self.end && !self.overtime && !self.exam_overtime {
            self.finish(false);
        }
    }

    pub(crate) fn advance(&mut self, minutes: i32, standby: bool) {
        let activity = if standby {
            doctor::Activity::Standby
        } else {
            doctor::Activity::Work
        };
        self.advance_for(minutes, activity);
    }

    fn cancel_preparations_on_failure(&mut self) {
        if self.phase == "fail" {
            for p in &mut self.patients {
                if p.surgery_preparing { p.cancel_surgery(); }
            }
        }
    }

    pub(super) fn check_stress(&mut self) -> bool {
        if self.phase == "game" && self.doctor.exhausted() {
            self.phase = "fail".into();
            self.refresh_score();
            return true;
        }
        false
    }

    // Wait to the next actual event, not a fixed duration. Normal shifts
    // stop no later than handoff, rescue overtime at its existing cap, and
    // extension-only followthrough has a finite horizon of outstanding work.
    pub(super) fn standby_until_event(&mut self) -> Result<(), String> {
        let target = if self.overtime {
            self.end.saturating_add(60)
        } else if self.exam_overtime {
            let mut horizon = self.now;
            for p in &self.patients {
                for due in p.pending_exams.iter().map(|e| e.due_at)
                    .chain(p.pending_referral.iter().map(|r| r.due_at))
                    .chain([p.ward_plan_due_at, p.surgery_until]) {
                    if due > 0 { horizon = horizon.max(due); }
                }
                if p.critical && !p.stabilized && p.countdown > 0
                    && matches!(p.status.as_str(), "active" | "waiting" | "examining" | "referring") {
                    horizon = horizon.max(self.now.saturating_add(p.countdown));
                }
            }
            let pending = self.patients.iter().any(|p| !p.pending_exams.is_empty()
                || p.pending_referral.is_some() || p.ward_plan_due_at > 0 || p.surgery_until > 0);
            if horizon == self.now && !pending {
                return Err("暂无可等待的事件，请先处理当前患者或腾出床位".into());
            }
            horizon
        } else {
            self.end
        };
        self.advance_to(target, doctor::Activity::Standby, true);
        Ok(())
    }

    pub(super) fn advance_for(&mut self, minutes: i32, activity: doctor::Activity) {
        self.advance_to(self.now.saturating_add(self.minutes(minutes)), activity, false);
    }

    fn advance_to(&mut self, requested_target: i32, activity: doctor::Activity, interrupt_on_event: bool) {
        let standby = matches!(activity, doctor::Activity::Standby);
        if self.phase != "game" {
            return;
        }
        // Admission, expedited bed transfer, and transfer-out have already
        // updated bed occupancy; finish their placement before assigning returns.
        let old = self.now;
        let limit = if self.overtime {
            self.end + 60
        } else if self.exam_overtime {
            i32::MAX
        } else {
            self.end
        };
        let target = requested_target.min(limit).max(old);
        let before = self.overtime;
        let work = matches!(activity, doctor::Activity::Work);
        // Diagnosis adjusts the doctor once when submitted. Work/rest, unlike
        // diagnoses, are charged only for time actually advanced.
        if matches!(activity, doctor::Activity::Diagnosis { .. }) {
            self.doctor.elapse(target - old, activity);
        }
        if self.check_stress() {
            self.cancel_preparations_on_failure();
            return;
        }
        self.assign_available_waiters();
        self.process_events(target, standby, work, interrupt_on_event);
        if standby {
            // A return can interrupt the planned wait. Carry only elapsed minutes.
            self.rest_minutes = (self.rest_minutes.rem_euclid(5) + self.now - old) % 5;
        }
        if self.phase != "game" {
            self.cancel_preparations_on_failure();
            self.refresh_rating();
            return;
        }
        if standby
            && self.department != "psychiatry"
            && self.now < self.end
            && matches!(self.difficulty.as_str(), "hard" | "hell")
            && rand::thread_rng().gen_bool((f64::from(self.now - old) / 60.).clamp(0., 1.))
        {
            self.arrival();
        }
        self.finish_patient_action();
        self.refresh_rating();
        if self.phase != "game" || self.now < self.end {
            return;
        }
        if !self.overtime && !self.overtime_settled && self.rescuing() {
            self.overtime = true;
        }
        self.finish_empty_overtime();
        if self.phase != "game" {
            return;
        }
        if self.overtime && !before {
            self.notify("已进入加班，仍有危重患者在抢救".into());
        }
    }

    pub(crate) fn raw_rating(&self) -> i32 {
        let s = &self.stats;
        let baseline = 100
            - 6 * s.wrong_diagnoses
            - 5 * s.wrong_treatments
            - 18 * s.deaths
            - 10 * i32::from(s.unstable_prognosis > 0)
            + (4 * s.consults).min(12)
            + (5 * s.stabilized).min(15)
            + s.completeness_rating
            + self.rating_clamp_offset;
        let (count, total) = self
            .patients
            .iter()
            .filter(|p| p.status == "active")
            .fold((0, 0), |(n, sum), p| (n + 1, sum + p.complexity));
        if count == 0 {
            return baseline;
        }
        let cap = f64::from(self.outpatient_capacity() + 6);
        let occupancy = (count as f64 / cap).min(1.);
        // 按总容量累计负荷，避免“治好轻症患者出院反而拉低剩余患者均值导致当班扣分”的倒挂。
        let load = total as f64 / cap;
        // JS Math.round 遇到负半数时向正无穷取整。
        (baseline as f64 + load - (occupancy * 15.).floor() + 0.5).floor() as i32
    }

    pub(crate) fn multiplier(&self) -> f64 {
        let difficulty = f64::from(self.difficulty_percent()) / 100.;
        if self.used_hints {
            difficulty * 0.80
        } else {
            difficulty
        }
    }

    pub(crate) fn refresh_rating(&mut self) {
        let raw = self.raw_rating();
        let clamped = raw.clamp(-100, 100);
        if raw != clamped {
            // 丢弃超出 [-100, 100] 的溢出缓冲，使后续加减分立即生效。
            self.rating_clamp_offset += clamped - raw;
        }
        self.rating = clamped;
        self.refresh_score();
    }

    // 交班和离院前的收据以当前显示的当班评价计分，避免提前计入尚未刷新的负荷。
    pub(crate) fn refresh_score(&mut self) {
        let s = &self.stats;
        let raw = 1000
            + 50 * s.correct_diagnoses
            + 40 * s.correct_treatments
            + 30 * s.stabilized
            + 20 * s.consults
            - 80 * s.wrong_diagnoses
            - 60 * s.wrong_treatments
            - 200 * s.deaths
            - 30 * s.left
            - 30 * s.unstable_discharges
            - 30 * s.harmful
            - 10 * s.extras
            + s.completeness_score
            - 50 * s.returns
            + 50 * s.successful_surgeries
            - 60 * s.wrong_surgeries
            - 30 * s.redundant_surgeries
            + self.rating;
        self.score = (raw.max(0) as f64 * self.multiplier()).floor() as i32;
        // Keep survival-based unlocks and the raw score separate from stars.
        // Carried reviews cannot earn another initial treatment this shift.
        let patients = self.patients.iter().filter(|p| !p.carried).count() as i32;
        let treated = s.correct_treatments;
        let ceiling = if treated == 0 {
            0
        } else if treated * 4 < patients {
            1
        } else if treated * 2 < patients || s.deaths > 0 {
            2
        } else {
            3
        };
        self.stars = ceiling.min(match self.score {
            900.. => 3,
            700.. => 2,
            500.. => 1,
            400.. if self.easy() => 1,
            _ => 0,
        });
    }

    pub(crate) fn finish(&mut self, early: bool) {
        if self.phase != "game" {
            return;
        }
        for p in &mut self.patients {
            // Only a legal next shift receives these durations. Store each clinical
            // deadline once, relative to this handoff, never to a day/night epoch.
            if !early && p.can_carry() {
                for order in &mut p.pending_exams { order.due_at = (order.due_at - self.now).max(0); }
                if p.ward_plan_due_at > 0 { p.ward_plan_due_at = (p.ward_plan_due_at - self.now).max(1); }
                if p.surgery_preparing { p.surgery_prep_until = (p.surgery_prep_until - self.now).max(0); }
            } else {
                p.pending_exams.clear();
            }
            if p.surgery_until > 0 { p.surgery_until = (p.surgery_until - self.now).max(1); }
        }
        self.early = early;
        self.phase = "handoff".into();
        self.refresh_score();
        if !early {
            if self.mode == "endless" {
                self.endless_best = self.endless_best.max(self.level);
            } else if (1..=8).contains(&self.level) {
                let best = &mut self.progress[(self.level - 1) as usize];
                *best = (*best).max(self.stars);
                self.unlocked = self.unlocked.max((self.level + 1).min(8));
            }
        }
    }
}

impl Patient {
    fn cancel_surgery(&mut self) {
        self.surgery_until = 0;
        self.surgery_prep_until = 0;
        self.surgery_preparing = false;
        self.surgery_id.clear();
    }

    fn clear_pending_after_death(&mut self) {
        self.slot.clear();
        self.pending_exams.clear();
        self.pending_referral = None;
        self.referral_returning = false;
        self.exam_returning = false;
        self.return_queue_due = None;
        self.exam_followthrough = false;
        self.exam_batch_done.clear();
        self.ward_plan_due_at = 0;
        self.ward_plan_orders.clear();
        self.cancel_surgery();
    }

    fn progress_minute(
        &mut self,
        rate: f64,
        windows: &CriticalWindows,
        allow_critical: bool,
        messages: &mut Vec<String>,
    ) {
        let was_unwell = self.critical || self.unstable;
        let was_counting = self.critical && !self.stabilized;
        let c = self.data();
        if allow_critical
            && !self.critical
            && c["canBecomeCritical"] == true
            && !self.stabilized
            && !self.prevented
        {
            let penalty = if self.outcome == "worsened" { 1.6 } else { 1. };
            self.progression -= rate
                * penalty
                * if self.correct == Some(false) {
                    1.25
                } else {
                    1.
                };
            if self.progression <= 0. {
                self.critical = true;
                self.severity = 5;
                self.complexity = (self.complexity - 12).clamp(-100, -91);
                self.face = "F6".into();
                self.critical_rescue_extension_used = false;
                self.critical_rescue_extension_minutes = 0;
                self.countdown = windows.for_case(c);
                messages.push("已转为危重，需立即处理".to_owned());
            }
        }
        if was_unwell && !self.ward_plan_complete() {
            self.deterioration -= rate;
            if self.deterioration <= 0. {
                // Preserve easy's legacy grace period, without applying the higher
                // difficulty rates twice (the minute is already scaled above).
                self.deterioration = if self.critical { 35. } else { 50. } / rate.min(1.);
                if self.severity < 5 {
                    self.severity += 1;
                    self.complexity = (self.complexity
                        + c["deteriorationStep"].as_i64().unwrap_or(-12) as i32)
                        .max(-100);
                    for i in [1, 0] {
                        if c["complexityProgression"][i]
                            .as_i64()
                            .is_some_and(|t| self.complexity as i64 <= t)
                        {
                            if let Some(face) = c["faceProgression"][i + 1].as_str() {
                                self.face = face.into();
                            }
                            break;
                        }
                    }
                    messages.push("病情加重".to_owned());
                }
            }
        }
        if was_counting { self.tick_countdown(messages); }
    }

    fn tick_countdown(&mut self, messages: &mut Vec<String>) {
        let old = self.countdown;
        self.countdown = self.countdown.saturating_sub(1).max(0);
        if self.countdown <= 0 {
            self.status = "deceased".into();
            self.slot.clear();
            messages.push("不幸去世".to_owned());
        } else if old > 20 && self.countdown <= 20 {
            messages.push(format!("危重 · 剩余约 {} 分钟", self.countdown));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day() -> Game {
        Game {
            phase: "game".into(),
            level: 1,
            critical_enabled: true,
            now: 480,
            end: 1020,
            ..Game::default()
        }
    }

    fn examining(countdown: i32, orders: &[(&str, i32)]) -> Game {
        let mut g = day();
        g.spawn(1);
        let p = &mut g.patients[0];
        assert!(p.critical);
        p.countdown = countdown;
        p.status = "examining".into();
        p.slot.clear();
        p.pending_exams = orders
            .iter()
            .map(|&(id, after)| PendingExam {
                id: id.into(),
                due_at: g.now + after,
            })
            .collect();
        g
    }



    #[test]
    fn merge_boundary_rest_before_terminal_deaths_and_business_events() {
        let mut g = day();
        g.doctor.adjust(35,0,0,0);
        let before = serde_json::to_value(&g.doctor).unwrap()["stress"].as_i64().unwrap();
        for _ in 0..2 { g.spawn(1); let p = g.patients.last_mut().unwrap(); p.critical = true; p.countdown = 5; }
        g.next_arrival = g.now + 5;
        g.advance(15,true);
        assert_eq!((g.now,g.phase.as_str(),g.stats.deaths,g.patients.len()),(485,"fail",2,2));
        assert_eq!(serde_json::to_value(&g.doctor).unwrap()["stress"],before-1);
    }

    #[test]
    fn merge_surgery_cannot_settle_early_even_from_internal_caller() {
        let mut g = day();
        g.spawn(1);
        let p = &mut g.patients[0];
        p.surgery_id = "burr_hole_drainage".into(); p.surgery_until = 485; p.surgery_done = true;
        g.settle_surgery(0);
        assert_eq!((g.patients[0].surgery_until,g.stats.redundant_surgeries),(485,0));
        g.advance_to(485,doctor::Activity::Reconfirm,false);
        g.settle_surgery(0);
        assert_eq!((g.patients[0].surgery_until,g.stats.redundant_surgeries),(0,1));
    }

    #[test]
    fn merge_multiple_scheduled_arrivals_in_one_action() {
        let mut g = day();
        g.critical_enabled = false;
        g.next_arrival = 481;
        g.advance_to(630,doctor::Activity::Reconfirm,false);
        let times: Vec<_> = g.patients.iter().map(|p| p.spawn).collect();
        assert!(times.len()>=3);
        assert_eq!(times[0],481);
        assert!(times.windows(2).all(|t| (40..=70).contains(&(t[1]-t[0]))));
        assert!((40..=70).contains(&(g.next_arrival-times.last().unwrap())));
    }

    #[test]
    fn merge_diagnosis_exhaustion_keeps_original_time() {
        let mut g = examining(8, &[("tsh", 3)]);
        g.doctor.adjust(89, 0, 0, 0);
        g.advance_for(10, doctor::Activity::Diagnosis { correct:false });
        assert_eq!((g.phase.as_str(), g.now), ("fail", 480));
        assert_eq!(g.patients[0].countdown, 8);
        assert!(g.patients[0].exams.is_empty());
    }

    #[test]
    fn merge_work_standby_and_night_units() {
        let mut g = examining(90, &[("tsh", 2)]);
        g.level = 2;
        g.doctor.adjust(40,0,0,0);
        let mut separate = g.clone();
        let s = |g:&Game| serde_json::to_value(&g.doctor).unwrap()["stress"].as_i64().unwrap();
        let before = s(&g);
        g.advance_to(490, doctor::Activity::Work, false);
        assert_eq!(s(&g), before + 3);
        separate.advance_to(482, doctor::Activity::Work, false);
        separate.advance_to(485, doctor::Activity::Work, false);
        assert_eq!(s(&separate), before);
        separate.advance_to(487, doctor::Activity::Standby, false);
        assert_eq!(s(&separate), before);
        separate.advance_to(490, doctor::Activity::Standby, false);
        assert_eq!(s(&separate), before - 1);
    }

    #[test]
    fn merge_dual_overtime_boundaries() {
        let mut g = examining(500, &[("tsh", 60), ("cbc", 65)]);
        g.end = g.now;
        g.overtime = true;
        g.register_exam_followthrough();
        g.spawn(1);
        g.patients[1].critical = true;
        g.patients[1].countdown = 500;
        let end = g.end;
        g.advance_to(end + 100, doctor::Activity::Reconfirm, false);
        assert_eq!((g.now, g.overtime, g.exam_overtime, g.stats.unstable_prognosis), (end+60,false,true,1));
        assert_eq!(g.patients[0].exams.len(), 1);
        g.advance_to(end+61, doctor::Activity::Reconfirm, false);
        assert_eq!(g.now,end+61);
        assert!(g.apply(&json!({"kind":"physical","i":1})).is_err(), "no resuming non-eligible rescue");
        g.advance_to(end+65, doctor::Activity::Reconfirm, false);
        assert_eq!((g.patients[0].status.as_str(),g.patients[0].exams.len()),("active",2));
        assert_eq!(g.stats.unstable_prognosis,1);
        g.apply(&json!({"kind":"discharge","i":0})).unwrap();
        assert_eq!((g.phase.as_str(),g.stats.unstable_prognosis),("handoff",1));
    }

    #[test]
    fn merge_preop_surgery_timeline() {
        let mut g = day();
        g.difficulty = "hard".into();
        g.spawn(1);
        let p = &mut g.patients[0];
        p.critical = true; p.stabilized = false; p.countdown = 100;
        p.surgery_done = true; // Redundant operation leaves the running clinical window intact.
        let start = g.now;
        let prep = g.minutes(10);
        assert_ne!(prep,10);
        let duration = all_surgeries().iter().find(|s| s["id"] == "burr_hole_drainage").unwrap()["durationMin"].as_i64().unwrap() as i32;
        g.apply(&json!({"kind":"surgery","i":0,"choices":["burr_hole_drainage"]})).unwrap();
        let due = start+prep+duration;
        assert_eq!((g.now, g.patients[0].countdown, g.patients[0].surgery_until), (start+prep,100-prep,due));
        g.advance_to(due+3, doctor::Activity::Reconfirm, false);
        assert_eq!((g.patients[0].countdown,g.stats.redundant_surgeries),(100-prep-3,1));
    }

    #[test]
    fn merge_multi_patient_carryover() {
        // End a day halfway through a scaled preparation. One additional case
        // is already in the operating room with its first treatment recorded.
        let mut g = day();
        g.difficulty = "hard".into();
        let case = 1;
        g.department = all_cases()[case]["department"].as_str().unwrap_or("psychiatry").into();
        g.mode = "endless".into();
        g.now = 1015;
        for n in 0..2 {
            g.spawn(case);
            let p = &mut g.patients[n];
            p.name = format!("handoff{n}");
            p.critical = false; p.needs_admission = true;
            p.status = "active".into(); p.slot = format!("wd-0{}",n+1);
            p.progression = 1e6; p.deterioration = 1e6;
        }
        let old_credit = FirstTreatmentCredit { score: 45, wrong_dx:false };
        g.patients[1].first_treatment_credit = Some(old_credit);
        g.patients[1].surgery_id = "burr_hole_drainage".into();
        g.patients[1].surgery_until = 1037;
        let duration = all_surgeries().iter().find(|s| s["id"]=="burr_hole_drainage").unwrap()["durationMin"].as_i64().unwrap() as i32;
        let remaining = g.minutes(10)-5;
        g.apply(&json!({"kind":"surgery","i":0,"choices":["burr_hole_drainage"]})).unwrap();
        assert_eq!(g.phase,"handoff");
        for action in [json!({"kind":"retry"}),json!({"kind":"next","department":"ent"}),json!({"kind":"start","department":"ent","mode":"endless","difficulty":"hard","level":1})] {
            let mut fresh = g.clone();
            fresh.apply(&action).unwrap();
            assert!(!fresh.patients.iter().any(|p| p.name.starts_with("handoff")));
        }
        // A mixed/loaded chart must not override the player's explicit decision
        // to switch department: carry is a shift transition, not a case-name filter.
        let mut switched = g.clone();
        switched.patients[0].case = all_cases().iter().position(|c| c["department"] == "ent").unwrap();
        switched.apply(&json!({"kind":"next", "department":"ent"})).unwrap();
        assert!(!switched.patients.iter().any(|p| p.name.starts_with("handoff")));
        g.apply(&json!({"kind":"next"})).unwrap();
        let a = g.patients.iter().position(|p| p.name=="handoff0").unwrap();
        let b = g.patients.iter().position(|p| p.name=="handoff1").unwrap();
        assert!(g.patients[a].surgery_preparing);
        assert!(g.patients[a].first_treatment_credit.is_none() && !g.patients[a].prior_success);
        assert_eq!(g.patients[b].first_treatment_credit.as_ref().unwrap().score,45);
        assert_ne!(g.patients[a].slot,g.patients[b].slot);
        let start = g.now;
        assert_eq!(g.patients[b].surgery_until,start+17);
        g.advance_to(start+remaining-1,doctor::Activity::Reconfirm,false);
        assert!(g.patients[a].surgery_preparing);
        g.advance_to(start+remaining,doctor::Activity::Reconfirm,false);
        assert!(!g.patients[a].surgery_preparing);
        assert_eq!(g.patients[a].surgery_until,start+remaining+duration);
        assert_eq!(g.stats.correct_treatments,0);
    }
    #[test]
    fn smart_standby_waits_past_fifteen_for_final_report_not_intermediate() {
        let mut g = examining(90, &[("cbc", 3), ("tsh", 27)]);
        let mut second = g.patients[0].clone();
        second.critical = false;
        second.pending_exams = vec![PendingExam { id: "glu".into(), due_at: 509 }];
        g.patients.push(second);
        g.next_arrival = 508;
        g.apply(&json!({"kind":"standby_until_event"})).unwrap();
        assert_eq!(g.now, 507, "pause at the first completed patient batch");
        assert_eq!(g.patients[0].status, "active");
        assert_eq!(g.patients[0].countdown, 63);
        assert_eq!(g.patients[0].exams.len(), 2);
        assert_eq!(g.patients[1].status, "examining");
        assert_eq!(g.next_arrival, 508, "later arrival was not consumed");
        g.apply(&json!({"kind":"standby_until_event"})).unwrap();
        assert_eq!(g.now, 508);
        assert!(g.patients.len() > 2, "scheduled arrival interrupts smart wait");
        assert_eq!(g.patients[1].status, "examining");
        g.apply(&json!({"kind":"standby_until_event"})).unwrap();
        assert_eq!(g.now, 509);
        assert_eq!(g.patients[1].status, "active");
        assert_eq!(g.patients[0].countdown, 61);
    }

    #[test]
    fn smart_standby_settles_all_same_minute_returns_and_death_still_wins() {
        let mut g = examining(7, &[("tsh", 7)]);
        let mut survivor = g.patients[0].clone();
        survivor.critical = false;
        survivor.countdown = 0;
        let mut another = survivor.clone();
        another.pending_exams[0].id = "cbc".into();
        g.patients.extend([survivor, another]);
        g.apply(&json!({"kind":"standby_until_event"})).unwrap();
        assert_eq!(g.now, 487);
        assert_eq!(g.patients[0].status, "deceased");
        assert!(g.patients[0].exams.is_empty());
        assert_eq!(g.patients[1].status, "active");
        assert_eq!(g.patients[2].status, "active");
        assert_eq!(g.stats.deaths, 1);
    }

    #[test]
    fn smart_standby_ages_discharge_monitor_only_for_elapsed_minutes() {
        let mut g = examining(90, &[("tsh", 3)]);
        g.patients[0].critical = false;
        g.spawn(0);
        let p = &mut g.patients[1];
        p.status = "discharged".into();
        p.slot.clear();
        p.monitor = json!({"active":true,"dischargedAt":480,"windowMinutes":5,"shouldDeteriorate":false});
        g.apply(&json!({"kind":"standby_until_event"})).unwrap();
        assert_eq!(g.now, 483);
        assert_eq!(g.patients[1].monitor["elapsedMinutes"], 3);
        g.apply(&json!({"kind":"standby","minutes":15})).unwrap();
        assert_eq!(g.patients[1].monitor["elapsedMinutes"], 5);
    }

    #[test]
    fn smart_standby_stops_on_actual_death_without_consuming_future_report() {
        let mut g = examining(3, &[("tsh", 7)]);
        let mut survivor = g.patients[0].clone();
        survivor.critical = false;
        survivor.pending_exams[0].due_at = 491;
        g.patients.push(survivor);
        g.apply(&json!({"kind":"standby_until_event"})).unwrap();
        assert_eq!(g.now, 483);
        assert_eq!(g.patients[0].status, "deceased");
        assert_eq!(g.patients[1].status, "examining");
        g.apply(&json!({"kind":"standby_until_event"})).unwrap();
        assert_eq!(g.now, 491);
        assert_eq!(g.patients[1].status, "active");
    }

    #[test]
    fn smart_standby_full_beds_stops_at_report_and_at_actual_return() {
        let mut g = examining(90, &[("tsh", 3)]);
        g.patients[0].critical = false;
        g.patients[0].exam_from_ward = false;
        let mut filler = g.patients[0].clone();
        filler.pending_exams.clear();
        filler.status = "active".into();
        filler.stabilized = true;
        for i in 1..=g.outpatient_capacity() {
            filler.slot = format!("op-{i:02}");
            g.patients.push(filler.clone());
        }
        g.patients[1].critical = true;
        g.patients[1].stabilized = false;
        g.patients[1].countdown = 7;
        g.next_arrival = 488;
        g.apply(&json!({"kind":"standby_until_event"})).unwrap();
        assert_eq!(g.now, 483);
        assert_eq!(g.patients[0].status, "waiting");
        assert!(g.patients[0].exam_returning);
        assert!(g.patients[0].pending_exams.is_empty());
        g.apply(&json!({"kind":"standby_until_event"})).unwrap();
        assert_eq!(g.now, 487);
        assert_eq!(g.patients[0].status, "active");
        assert_eq!(g.next_arrival, 488);
    }

    #[test]
    fn smart_standby_stops_on_critical_warning_before_deadline() {
        let mut g = day();
        g.spawn(1);
        g.patients[0].countdown = 25;
        g.next_arrival = 510;
        g.apply(&json!({"kind":"standby_until_event"})).unwrap();
        assert_eq!(g.now, 485);
        assert_eq!(g.patients[0].countdown, 20);
        assert_eq!(g.patients[0].status, "active");
        assert_eq!(g.next_arrival, 510);
    }

    #[test]
    fn smart_standby_stops_on_arrival_even_without_exams() {
        let mut g = day();
        g.next_arrival = 517;
        g.apply(&json!({"kind":"standby_until_event"})).unwrap();
        assert_eq!(g.now, 517);
        assert_eq!(g.patients.len(), 1);
        assert!(g.next_arrival > 517);
    }

    #[test]
    fn smart_standby_keeps_fixed_options_and_rescue_cap() {
        let mut g = examining(100, &[("tsh", 7)]);
        g.patients[0].critical = false;
        g.apply(&json!({"kind":"standby","minutes":30})).unwrap();
        assert_eq!(g.now, 510);
        assert_eq!(g.patients[0].status, "active");
        let mut g = day();
        g.now = g.end;
        g.overtime = true;
        g.spawn(1);
        g.patients[0].countdown = 200;
        g.apply(&json!({"kind":"standby_until_event"})).unwrap();
        assert_eq!(g.now, 1080);
        assert_eq!(g.patients[0].countdown, 140);
        assert_eq!(g.phase, "handoff");
    }

    #[test]
    fn smart_standby_stops_at_surgery_or_ward_plan_completion() {
        let mut g = day();
        g.spawn(1);
        g.patients[0].countdown = 100;
        g.patients[0].surgery_until = 523;
        g.patients[0].surgery_id = "test_wrong_operation".into();
        g.apply(&json!({"kind":"standby_until_event"})).unwrap();
        assert_eq!(g.now, 523);
        assert_eq!(g.patients[0].surgery_until, 0);
        assert_eq!(g.stats.wrong_surgeries, 1);
        let mut g = day();
        let case = cases().iter().position(|c| c["wardPlan"].is_object()).unwrap();
        g.spawn(case);
        let p = &mut g.patients[0];
        p.slot = "wd-01".into();
        p.critical = false;
        p.ward_plan_due_at = 506;
        g.apply(&json!({"kind":"standby_until_event"})).unwrap();
        assert_eq!(g.now, 506);
        assert_eq!(g.patients[0].ward_plan_due_at, 0);
        assert!(g.patients[0].ward_plan_result.is_object());
    }

    #[test]
    fn smart_standby_handles_exam_overtime_and_no_actionable_event() {
        let mut g = examining(90, &[("tsh", 25)]);
        g.patients[0].critical = false;
        g.end = g.now;
        g.exam_overtime = true;
        g.patients[0].exam_followthrough = true;
        g.apply(&json!({"kind":"standby_until_event"})).unwrap();
        assert_eq!(g.now, 505);
        assert_eq!(g.patients[0].status, "active");
        assert!(g.exam_overtime);
        assert!(g.apply(&json!({"kind":"standby_until_event"})).is_err());
        assert_eq!(g.now, 505);
    }

    #[test]
    fn timeline_critical_transition_only_spends_time_after_minute_25() {
        let mut long = Game {
            difficulty: "hell".into(),
            ..day()
        };
        long.spawn(45);
        long.patients[0].progression = 50.; // hell: two progression units per actual minute
        let mut split = long.clone();
        long.advance(30, true); // 40 actual minutes
        split.advance(15, true);
        split.advance(15, true); // 20 + 20 actual minutes
        for g in [&long, &split] {
            let p = &g.patients[0];
            assert_eq!(
                (g.now, p.status.as_str(), p.critical, p.countdown),
                (520, "active", true, 25)
            );
            let conversion = g
                .notice_log
                .iter()
                .find(|n| n.text.contains("转为危重"))
                .unwrap();
            assert_eq!(conversion.at, 505);
        }
    }

    #[test]
    fn timeline_dead_before_result_gets_no_report_or_reward() {
        let mut g = examining(5, &[("tsh", 20)]);
        let balance = g.coins;
        g.advance(20, true);
        let p = &g.patients[0];
        assert_eq!((p.status.as_str(), g.stats.deaths), ("deceased", 1));
        assert!(p.exams.is_empty() && p.pending_exams.is_empty());
        assert_eq!(g.coins, balance);
    }

    #[test]
    fn timeline_expiry_wins_a_tie_with_the_final_report() {
        let mut g = examining(5, &[("tsh", 5)]);
        g.advance(20, true);
        let p = &g.patients[0];
        assert!(p.exams.is_empty());
        assert_eq!((p.status.as_str(), g.stats.deaths), ("deceased", 1));
        assert!(!g.notice_log.iter().any(|n| n.kind == "lab"));
    }

    #[test]
    fn timeline_alive_exam_return_keeps_remaining_countdown() {
        let mut g = examining(25, &[("tsh", 15)]);
        g.advance(20, true);
        let p = &g.patients[0];
        assert_eq!(
            (p.status.as_str(), p.countdown, g.stats.deaths),
            ("active", 5, 0)
        );
        assert_eq!(p.exams[0]["completedAt"], 495);
    }

    #[test]
    fn timeline_critical_patient_dies_while_waiting_for_bed_after_exam_return() {
        let mut g = examining(5, &[("tsh", 2)]);
        g.patients[0].exam_from_ward = true;
        // Occupy every ward bed so the returned patient cannot resume care.
        for n in 1..=6 {
            let mut blocker = g.patients[0].clone();
            blocker.name = format!("占床患者{n}");
            blocker.status = "active".into();
            blocker.slot = format!("wd-{n:02}");
            blocker.critical = false;
            blocker.stabilized = true;
            blocker.countdown = 0;
            blocker.pending_exams.clear();
            g.patients.push(blocker);
        }
        g.advance(10, true);
        let p = &g.patients[0];
        assert_eq!(p.status, "deceased");
        assert_eq!(p.countdown, 0);
        assert!(p.exams.iter().any(|exam| exam["id"] == "tsh"));
        assert_eq!(g.stats.deaths, 1);
    }

    #[test]
    fn timeline_simultaneous_reports_before_expiry_only() {
        let mut g = examining(10, &[("cbc", 5), ("ecg", 5), ("tsh", 12)]);
        g.advance(15, false);
        let p = &g.patients[0];
        let results: Vec<_> = p
            .exams
            .iter()
            .map(|e| {
                (
                    e["id"].as_str().unwrap(),
                    e["completedAt"].as_i64().unwrap(),
                )
            })
            .collect();
        assert_eq!(results, [("cbc", 485), ("ecg", 485)]);
        assert_eq!((p.status.as_str(), g.stats.deaths), ("deceased", 1));
    }

    #[test]
    fn timeline_surgery_pauses_countdown_until_completion() {
        let mut g = day();
        g.spawn(1);
        let p = &mut g.patients[0];
        p.countdown = 40;
        p.surgery_until = 495;
        p.surgery_id = "test_wrong_operation".into();
        g.advance(20, false);
        let p = &g.patients[0];
        // Failed surgery takes 15 off 40; only five postoperative minutes have elapsed.
        assert_eq!(p.countdown, 20);
        assert_eq!(p.surgery_history[0]["completedAt"], "08:15");
        assert_eq!(g.stats.wrong_surgeries, 1);
    }

    #[test]
    fn timeline_overdue_report_resumes_at_current_time_not_in_the_past() {
        let mut g = examining(25, &[("tsh", -5)]);
        g.advance(5, true);
        assert_eq!(g.patients[0].countdown, 20);
        assert_eq!(g.patients[0].spawn, 480);
        assert!(g.notice_log.iter().all(|n| n.at >= 480));
    }

    #[test]
    fn timeline_finished_exam_before_handoff_is_not_pending_at_handoff() {
        let mut long = examining(90, &[("tsh", 5)]);
        long.patients[0].critical = false;
        long.patients[0].prevented = true;
        long.end = 500;
        long.next_arrival = long.end + 5;
        let mut split = long.clone();
        long.advance(20, true);
        split.advance(10, true);
        split.advance(10, true);
        for g in [&long, &split] {
            assert_eq!(
                (g.now, g.phase.as_str(), g.exam_overtime),
                (500, "handoff", false)
            );
            assert_eq!(g.patients.len(), 1);
        }
    }

    #[test]
    fn timeline_monitor_releases_scheduled_followup_at_its_expiry() {
        let mut long = day();
        long.spawn(0);
        let p = &mut long.patients[0];
        p.status = "discharged".into();
        p.slot.clear();
        p.severity = 5;
        p.followup = 482;
        p.monitor = json!({"active":true, "dischargedAt":480, "windowMinutes":5,
                           "shouldDeteriorate":false});
        let mut split = long.clone();
        long.advance(15, false);
        split.advance(5, false);
        split.advance(10, false);
        for g in [&long, &split] {
            assert_eq!(g.patients.len(), 2);
            let visit = &g.patients[1];
            assert_eq!((visit.spawn, visit.countdown), (485, 60));
            assert_eq!(g.patients[0].monitor["elapsedMinutes"], 5);
        }
    }

    #[test]
    fn timeline_monitor_window_keeps_absolute_discharge_deadline_across_actions() {
        let mut g = day();
        g.spawn(0);
        g.now = 485;
        let p = &mut g.patients[0];
        p.status = "discharged".into();
        p.slot.clear();
        p.severity = 5;
        p.followup = 482;
        p.monitor = json!({"active":true, "dischargedAt":480, "windowMinutes":5,
                           "elapsedMinutes":0, "shouldDeteriorate":false});
        g.advance(1, false);
        // A one-minute request is rounded to the engine's five-minute action
        // unit. The monitor expires at its absolute deadline (485), and the
        // overdue follow-up is released at that event boundary, not at 490.
        assert_eq!(g.now, 490);
        assert_eq!(g.patients[0].monitor["elapsedMinutes"], 5);
        assert_eq!(g.patients[0].monitor["active"], false);
        assert_eq!(g.patients.len(), 2);
        assert_eq!(g.patients[1].spawn, 485);
    }

    #[test]
    fn smart_wait_does_not_extend_an_already_elapsed_monitor_window() {
        let mut g = day();
        g.spawn(0);
        g.now = 485;
        let p = &mut g.patients[0];
        p.status = "discharged".into();
        p.slot.clear();
        p.severity = 5;
        p.followup = 482;
        p.monitor = json!({"active":true, "dischargedAt":480, "windowMinutes":5,
                           "elapsedMinutes":0, "shouldDeteriorate":false});
        g.standby_until_event().unwrap();
        assert_eq!(g.now, 485);
        assert_eq!(g.patients[0].monitor["elapsedMinutes"], 5);
        assert_eq!(g.patients[0].monitor["active"], false);
        assert_eq!(g.patients.len(), 2);
        assert_eq!(g.patients[1].spawn, 485);
    }

    #[test]
    fn timeline_expiry_cancels_inflight_ward_plan_without_scoring() {
        let mut g = day();
        let case = cases()
            .iter()
            .position(|c| c["wardPlan"].is_object())
            .unwrap();
        g.spawn(case);
        let p = &mut g.patients[0];
        p.slot = "wd-01".into();
        p.critical = true;
        p.countdown = 5;
        p.ward_plan_due_at = 490;
        g.advance(10, false);
        let p = &g.patients[0];
        assert_eq!(p.status, "deceased");
        assert!(p.ward_plan_result.is_null());
        assert_eq!(p.ward_plan_due_at, 0);
    }

    #[test]
    fn timeline_no_elapsed_time_at_shift_boundary_grants_no_free_rest() {
        let mut g = examining(25, &[("tsh", 5)]);
        g.end = g.now;
        let before = serde_json::to_value(&g.doctor).unwrap();
        g.advance(15, true);
        assert_eq!(g.now, 480);
        assert_eq!(g.patients[0].countdown, 25);
        assert!(g.exam_overtime);
        assert_eq!(serde_json::to_value(&g.doctor).unwrap(), before);
    }

    #[test]
    fn timeline_specialty_checkpoint_occurs_once_at_scheduled_minute() {
        let mut long = Game {
            department: "cardiology".into(),
            difficulty: "hell".into(),
            now: 680,
            ..day()
        };
        let mut split = long.clone();
        long.advance(30, false);
        split.advance(15, false);
        split.advance(15, false);
        for g in [&long, &split] {
            assert_eq!(g.patients.len(), 1);
            let p = &g.patients[0];
            let start = g.critical_windows().for_case(p.data());
            assert_eq!((g.now, p.spawn, p.countdown), (720, 696, start - 24));
        }
    }

    #[test]
    fn timeline_failed_work_charges_only_elapsed_units_across_reports() {
        for (level, until_death) in [(1, 1), (1, 7), (2, 10), (2, 14)] {
            let mut g = Game {
                difficulty: "hell".into(),
                level,
                ..day()
            };
            g.spawn(1);
            g.patients[0].countdown = until_death;
            g.stats.deaths = 1;
            g.spawn(0);
            g.patients[1].status = "examining".into();
            g.patients[1].slot.clear();
            g.patients[1].pending_exams = vec![
                PendingExam {
                    id: "tsh".into(),
                    due_at: 484,
                },
                PendingExam {
                    id: "glu".into(),
                    due_at: 488,
                },
            ];
            g.advance(15, false);
            let d = serde_json::to_value(&g.doctor).unwrap();
            let work = until_death / 5;
            let fatigue = if level == 2 { until_death / 10 } else { 0 };
            assert_eq!((g.now, g.phase.as_str()), (480 + until_death, "fail"));
            assert_eq!(d["stress"], 10 + work + fatigue);
            assert_eq!(d["energy"], 100 - work - fatigue);
            assert_eq!(d["focus"], 90 - work);
        }
    }

    #[test]
    fn timeline_failed_diagnosis_still_has_its_single_immediate_effect() {
        let mut g = day();
        g.spawn(1);
        g.stats.deaths = 1;
        g.patients[0].countdown = 1;
        g.advance_for(5, doctor::Activity::Diagnosis { correct: true });
        let d = serde_json::to_value(&g.doctor).unwrap();
        assert_eq!((g.now, g.phase.as_str()), (481, "fail"));
        assert_eq!(d["stress"], 8);
        assert_eq!(d["energy"], 100);
        assert_eq!(d["focus"], 92);
        assert_eq!(d["morale"], 77);
    }

    #[test]
    fn timeline_overdue_report_batches_return_in_original_due_order() {
        let mut g = day();
        for _ in 0..8 {
            g.spawn(0); // leave one free room
            g.patients.last_mut().unwrap().prevented = true;
        }
        for orders in [vec![("tsh", 470), ("glu", 479)], vec![("cbc", 475)]] {
            g.spawn(0);
            let p = g.patients.last_mut().unwrap();
            p.status = "examining".into();
            p.slot.clear();
            p.pending_exams = orders
                .into_iter()
                .map(|(id, due_at)| PendingExam {
                    id: id.into(),
                    due_at,
                })
                .collect();
        }
        g.advance(5, true);
        let a = &g.patients[8];
        let b = &g.patients[9];
        assert_eq!(
            (a.status.as_str(), b.status.as_str()),
            ("waiting", "active")
        );
        assert_eq!(a.exams.len(), 2);
        assert_eq!(b.exams.len(), 1);
        assert!(g.notice_log.iter().all(|notice| notice.at >= 480));
        assert_eq!(b.spawn, 480);
    }

    #[test]
    fn timeline_standby_closing_allows_due_arrival_and_followup_only_before_handoff() {
        for offset in [-1, 0] {
            let mut g = day();
            g.spawn(1);
            g.patients[0].countdown = 70;
            g.spawn(0);
            g.patients[1].status = "discharged".into();
            g.patients[1].slot.clear();
            g.end = 490;
            g.next_arrival = g.end + offset;
            g.patients[1].followup = g.end + offset;
            g.advance(15, true);
            assert!(g.overtime);
            assert_eq!(g.now, 490);
            assert_eq!(g.patients.len(), if offset < 0 { 4 } else { 2 });
        }
    }

    #[test]
    fn score_includes_load_surgery_and_return_penalties() {
        let mut g = day();
        g.spawn(0); // 首例复杂度 -24，日班容量 15（占用率 1/15）。
        g.stats = Stats {
            correct_diagnoses: 1,
            correct_treatments: 1,
            stabilized: 1,
            consults: 1,
            wrong_diagnoses: 1,
            wrong_treatments: 1,
            deaths: 1,
            left: 1,
            unstable_discharges: 1,
            harmful: 1,
            extras: 1,
            completeness_score: 40,
            completeness_rating: 8,
            unstable_prognosis: 1,
            returns: 1,
            successful_surgeries: 1,
            wrong_surgeries: 1,
            redundant_surgeries: 1,
            ..Stats::default()
        };
        g.refresh_rating();
        assert_eq!((g.rating, g.score, g.stars), (75, 725, 2));
        g.used_hints = true;
        g.difficulty = "easy".into();
        g.finish(true);
        assert_eq!((g.score, g.stars, g.unlocked), (464, 1, 1));
    }

    #[test]
    fn discharging_mild_patient_with_good_score_never_lowers_rating() {
        let mut g = day();
        g.spawn(0); // 轻症（焦虑）
        let mild_idx = 0;
        let severe_idx = 1;
        // 放入一名高复杂度重症患者，模拟原先“均值负荷倒挂”场景。
        g.spawn(1);
        g.patients[mild_idx].complexity = 0;
        g.patients[severe_idx].complexity = -60;
        g.refresh_rating();

        // 给轻症患者完成查体、检查、正确诊断与有效治疗后出院。
        g.apply(&serde_json::json!({"kind":"physical","i":mild_idx}))
            .unwrap();
        g.apply(&serde_json::json!({"kind":"exam","i":mild_idx,"choices":["ecg"]}))
            .unwrap();
        g.advance(60, true);
        g.apply(&serde_json::json!({"kind":"diagnosis","i":mild_idx,"choices":["anxiety"]}))
            .unwrap();
        g.apply(
            &serde_json::json!({"kind":"drug","i":mild_idx,"choices":["sertraline","lorazepam"]}),
        )
        .unwrap();
        g.apply(&serde_json::json!({"kind":"device","i":mild_idx,"choices":["bp_monitor"]}))
            .unwrap();
        let before = g.rating;
        g.apply(&serde_json::json!({"kind":"discharge","i":mild_idx}))
            .unwrap();
        let receipt = &g.patients[mild_idx].report["receipt"];
        let total = g.patients[mild_idx].report["totalScore"].as_i64().unwrap();
        assert!(total >= 75, "expected good score, got {total}");
        assert!(
            receipt["loadDelta"].as_i64().unwrap() >= 0,
            "discharging mild patient should not worsen load: {receipt}"
        );
        assert!(
            receipt["ratingNet"].as_i64().unwrap() > 0 && g.rating > before,
            "good discharge should increase shift rating: before={before}, after={}, receipt={receipt}",
            g.rating
        );
    }

    #[test]
    fn rating_has_no_overflow_buffer_above_hundred_or_below_minus_hundred() {
        let mut g = day();
        g.stats.completeness_rating = 40;
        g.refresh_rating();
        assert_eq!(g.rating, 100);
        assert_eq!(g.raw_rating(), 100);
        // 扣 10 分后应立刻掉到 90，而不是停留在 100。
        g.stats.completeness_rating -= 10;
        g.refresh_rating();
        assert_eq!(g.rating, 90);

        // 下限同样不保留负向溢出缓冲。
        g.stats.completeness_rating -= 300;
        g.refresh_rating();
        assert_eq!(g.rating, -100);
        assert_eq!(g.raw_rating(), -100);
        g.stats.completeness_rating += 8;
        g.refresh_rating();
        assert_eq!(g.rating, -92);
    }

    #[test]
    fn discharge_receipt_includes_same_minute_bed_assignment() {
        for level in [1, 2] {
            for kind in ["none", "ordinary", "exam", "referral", "critical", "exam_overtime"] {
                let mut g = day();
                g.level = level;
                g.unlocked = level;
                g.difficulty = "easy".into();
                g.critical_enabled = false;
                g.now = if level == 1 { 480 } else { 1020 };
                g.end = if level == 1 { 1020 } else { 1920 };
                g.next_arrival = 0;
                g.spawn(0);
                // Populate the real outpatient capacity with quiet, distinct occupants.
                let template = g.patients[0].clone();
                for bed in 2..=g.outpatient_capacity() {
                    let mut p = template.clone();
                    p.slot = format!("op-{bed:02}");
                    g.patients.push(p);
                }
                let target_slot = g.patients[0].slot.clone();
                if kind != "none" {
                    let mut p = template.clone();
                    p.status = "waiting".into();
                    p.slot.clear();
                    p.complexity = -60;
                    if kind == "critical" {
                        g.difficulty = "hard".into();
                        g.critical_enabled = true;
                        p.critical = true;
                        p.unstable = true;
                        p.countdown = 21;
                    }
                    p.exam_returning = matches!(kind, "exam" | "exam_overtime");
                    p.referral_returning = kind == "referral";
                    p.exam_batch_done = if p.exam_returning { vec!["tsh".into()] } else { vec![] };
                    if kind == "exam_overtime" {
                        g.now = g.end;
                        g.exam_overtime = true;
                        p.exam_followthrough = true;
                        g.patients[0].exam_followthrough = true;
                    }
                    g.patients.push(p);
                }
                g.refresh_rating();
                let (before, score_before, now) = (g.rating, g.score, g.now);
                g.apply(&json!({"kind":"discharge","i":0})).unwrap();
                assert_eq!(g.now, now);
                assert_eq!(g.patients[0].status, "discharged");
                if kind != "none" { assert_eq!(g.patients.last().unwrap().slot, target_slot); }
                if kind == "critical" { assert_eq!(g.patients.last().unwrap().countdown, 21); }
                let report = &g.patients[0].report;
                let r = &report["receipt"];
                assert_eq!(r["ratingBefore"], before, "{level}/{kind}");
                assert_eq!(r["scoreBefore"], score_before, "{level}/{kind}");
                assert_eq!(r["ratingAfter"], g.rating, "{level}/{kind}");
                assert_eq!(r["scoreAfter"], g.score, "{level}/{kind}");
                assert_eq!(r["ratingNet"], g.rating-before, "{level}/{kind}");
                assert_eq!(r["scoreNet"], g.score-score_before, "{level}/{kind}");
                let points = |v: &V| v.as_i64().unwrap() as i32;
                assert_eq!(points(&r["loadDelta"]) + points(&report["ratingDelta"]) - points(&r["previousRating"]) + points(&r["adjustment"]), g.rating-before);
                let suffix = format!("当班净变化 {:+} · 总分 {:+}", g.rating-before, g.score-score_before);
                let notice = g.notice_log.iter().find(|n| n.kind == "followup" && n.patient == Some(0)).unwrap();
                assert!(notice.text.ends_with(&suffix), "{level}/{kind}: {}", notice.text);
                if kind != "none" {
                    let arrival = g.notice_log.iter().rev().find(|n| n.patient == Some(g.patients.len()-1)).unwrap();
                    assert!(arrival.id > notice.id, "discharge notice precedes new/returning bed assignment");
                }
                assert!(g.notices.iter().any(|n| n.ends_with(&suffix)));
                let restored = Game::load(&serde_json::to_string(&g).unwrap()).unwrap();
                assert_eq!(restored.patients[0].report, *report);
            }
        }
    }

    #[test]
    fn discharge_receipt_final_action_includes_last_followthrough_handoff() {
        let mut g = day();
        g.difficulty = "easy".into();
        g.critical_enabled = false;
        g.spawn(0);
        g.now = g.end + 10;
        g.exam_overtime = true;
        g.patients[0].exam_followthrough = true;
        g.next_arrival = 0;
        g.refresh_rating();
        g.apply(&json!({"kind":"discharge","i":0})).unwrap();
        assert_eq!((g.now, g.phase.as_str()), (1030, "handoff"));
        let r = &g.patients[0].report["receipt"];
        assert_eq!(r["scoreAfter"], g.score);
        assert_eq!(r["ratingAfter"], g.rating);
        assert_eq!(g.stats.finished, 1);
    }

    #[test]
    fn expedited_bed_release_receipt_stays_with_discharged_patient() {
        let mut g = day();
        g.difficulty = "easy".into();
        g.critical_enabled = false;
        g.next_arrival = 0;
        g.spawn(0);
        let template = g.patients[0].clone();
        for bed in 1..=6 {
            let mut p = template.clone();
            p.slot = format!("wd-{bed:02}");
            p.admitted = true;
            // Avoid a randomized deterioration return during expedited
            // admission's 15-minute action; this test isolates receipt scope.
            p.correct = Some(true);
            p.diagnosis = p.data()["correctDiagnosisId"].as_str().unwrap().into();
            p.outcome = "improved".into();
            p.stabilized = true;
            p.unstable = false;
            g.patients.push(p);
        }
        g.refresh_rating();
        let mut discharge_only = g.clone();
        discharge_only.apply(&json!({"kind":"discharge","i":1})).unwrap();
        let expected = discharge_only.patients[1].report["receipt"].clone();
        g.apply(&json!({"kind":"expedite","i":0,"choices":["1"]})).unwrap();
        assert_eq!(g.patients[0].slot, "wd-01");
        assert_eq!(g.patients[1].status, "discharged");
        assert!(g.now > discharge_only.now);
        assert_eq!(g.patients[1].report["receipt"], expected);
    }

    #[test]
    fn opening_score_keeps_displayed_rating_for_handoff_and_receipt() {
        let mut g = day();
        g.spawn(0);
        let mut handoff = g.clone();
        handoff.finish(true);
        assert_eq!((handoff.rating, handoff.score), (100, 1100));
        g.clinical(0, "discharge", vec![]).unwrap();
        assert_eq!(g.patients[0].report["receipt"]["scoreBefore"], 1100);
    }

    #[test]
    fn historical_handoff_preserves_cancelled_exams_across_restore_and_retry() {
        for level in [1,2] {
            let mut g = day();
            g.mode = "endless".into();
            g.level = level;
            g.critical_enabled = false;
            g.now = if level == 1 { 480 } else { 1020 };
            g.end = if level == 1 { 1020 } else { 1920 };
            g.next_arrival = 0;
            g.spawn(0);
            g.apply(&json!({"kind":"exam","i":0,"choices":["tsh"]})).unwrap();
            assert_eq!(g.patients[0].status, "examining");
            assert!(!g.patients[0].pending_exams.is_empty());
            let clock = g.now;
            g.apply(&json!({"kind":"finish"})).unwrap();
            assert_eq!((g.phase.as_str(),g.now,g.early),("handoff",clock,true));
            let p = &g.patients[0];
            assert_eq!(p.status,"examining");
            assert!(p.slot.is_empty() && p.pending_exams.is_empty() && !p.exam_returning && p.exams.is_empty());
            let saved = serde_json::to_value(p).unwrap();
            let mut restored = Game::load(&serde_json::to_string(&g).unwrap()).unwrap();
            assert_eq!(serde_json::to_value(&restored.patients[0]).unwrap(),saved);
            assert_eq!((restored.score,restored.rating,restored.now),(g.score,g.rating,g.now));
            assert!(restored.apply(&json!({"kind":"next"})).is_err(),"early finish is not a valid advance");
            restored.apply(&json!({"kind":"retry"})).unwrap();
            assert_eq!((restored.phase.as_str(),restored.level),("game",level));
            assert!(restored.patients.iter().all(|p| !p.carried && !p.exam_returning && p.pending_exams.is_empty()));
        }
    }

    #[test]
    fn empty_exam_queue_is_repaired_only_for_the_live_simulation() {
        let mut live = day();
        live.critical_enabled = false;
        live.spawn(0);
        let patient = &mut live.patients[0];
        patient.status = "examining".into();
        patient.slot.clear();
        patient.pending_exams.clear();
        for phase in ["game","handoff","fail"] {
            let mut g = live.clone();
            g.phase = phase.into();
            let restored = Game::load(&serde_json::to_string(&g).unwrap()).unwrap();
            let p = &restored.patients[0];
            assert_eq!((p.status.as_str(),p.exam_returning),if phase == "game" {("waiting",true)} else {("examining",false)},"phase={phase}");
            assert!(p.pending_exams.is_empty() && p.exams.is_empty());
        }
    }

    #[test]
    fn ordinary_exam_followthrough_finishes_and_next_shift_does_not_carry_it() {
        let mut g = day();
        g.mode = "endless".into();
        g.critical_enabled = false;
        g.difficulty = "easy".into();
        g.now = g.end - 1;
        g.next_arrival = 0;
        g.spawn(0);
        g.apply(&json!({"kind":"exam","i":0,"choices":["tsh"]})).unwrap();
        assert_eq!(g.patients[0].status,"examining");
        let due = g.patients[0].pending_exams[0].due_at;
        g.apply(&json!({"kind":"standby_until_event"})).unwrap();
        assert_eq!((g.phase.as_str(), g.now), ("game", g.end));
        assert!(g.exam_overtime);
        g.apply(&json!({"kind":"standby_until_event"})).unwrap();
        assert_eq!((g.phase.as_str(),g.patients[0].status.as_str(),g.now),("game","active",due));
        assert!(g.patients[0].exams.iter().any(|e| e["id"]=="tsh"));
        g.apply(&json!({"kind":"discharge","i":0})).unwrap();
        assert_eq!(g.phase,"handoff");
        assert!(!g.early);
        let mut reload = Game::load(&serde_json::to_string(&g).unwrap()).unwrap();
        assert_eq!(serde_json::to_value(&reload.patients[0]).unwrap(),serde_json::to_value(&g.patients[0]).unwrap());
        reload.apply(&json!({"kind":"next","department":"psychiatry"})).unwrap();
        assert_eq!(reload.level,2);
        assert!(reload.patients.iter().all(|p| !p.carried && !p.exam_returning && p.pending_exams.is_empty()));
    }

    #[test]
    fn early_handoff_does_not_record_progress() {
        let mut g = day();
        g.finish(true);
        assert_eq!((g.stars, g.progress[0], g.unlocked), (0, 0, 1));
        g.phase = "game".into();
        g.now = 1015;
        g.advance(15, true);
        assert_eq!(g.phase, "handoff");
        assert_eq!((g.now, g.progress[0], g.unlocked), (1020, 0, 2));
    }

    #[test]
    fn campaign_eighth_opens_with_huang_without_forcing_endless_or_extra_arrivals() {
        let huang = cases()
            .iter()
            .position(|c| c["id"] == "psy_acute_toxic_delirium_huang")
            .unwrap();
        let mut g = Game {
            unlocked: 8,
            ..Game::default()
        };
        for difficulty in ["easy", "normal", "hard", "hell"] {
            let start = json!({"kind":"start","mode":"campaign","department":"psychiatry","difficulty":difficulty,"level":8});
            g.apply(&start).unwrap();
            assert_eq!(
                (
                    g.patients[0].case,
                    g.patients[0].name.as_str(),
                    g.patients[0].spawn
                ),
                (huang, "黄春风", 1020)
            );
            assert_eq!(g.patients.len(), 3);
            assert_eq!(g.patients.iter().filter(|p| p.case == huang).count(), 1);
            assert_eq!(g.patients[0].critical, g.critical_enabled);
        }
        for (mode, level) in [("endless", 8), ("campaign", 7)] {
            g.apply(&json!({"kind":"start","mode":mode,"department":"psychiatry","difficulty":"easy","level":level})).unwrap();
            assert!(g.patients.iter().all(|p| p.case != huang));
        }
    }

    #[test]
    fn enlarged_pool_cannot_raise_normal_critical_draw_probability() {
        let expanded: Vec<_> = (0..cases().len()).collect();
        for night in [false, true] {
            let (reference_critical, reference_ordinary) = arrival_totals(
                cases().iter().filter(|c| c["expansionCategory"].is_null()),
                night,
            );
            let (critical, ordinary) = arrival_totals(cases().iter(), night);
            let scaled = critical * normal_critical_scale(&expanded, night);
            assert!(
                scaled / (scaled + ordinary)
                    <= reference_critical / (reference_critical + reference_ordinary) + 1e-10
            );
        }
    }

    #[test]
    fn normal_no_forced_critical_on_last_night() {
        let mut g = Game {
            level: 8,
            unlocked: 8,
            ..day()
        };
        g.start_shift();
        assert_eq!((g.now, g.end, g.patients.len()), (1020, 1920, 3));
        assert!(g.patients.iter().filter(|p| p.critical).count() <= 1);
        g.next_arrival = 0;
        g.now = 1375;
        g.advance(10, false);
        assert_eq!(g.patients.len(), 3);
    }

    #[test]
    fn sequential_critical_deaths_fail_even_at_handoff() {
        let mut g = day();
        g.now = g.end - 10;
        for i in [1, 4] {
            g.spawn(i);
            g.patients.last_mut().unwrap().countdown = 5;
            g.advance(5, true);
        }
        assert_eq!(g.phase, "fail");
        assert_eq!((g.stats.deaths, g.unlocked), (2, 1));
    }

    #[test]
    fn last_patient_discharge_or_death_finishes_overtime_normally() {
        for discharge in [true, false] {
            let mut g = day();
            g.now = g.end - 5;
            g.spawn(1);
            g.advance(5, false);
            assert!(g.overtime);
            if discharge {
                g.clinical(0, "discharge", vec![]).unwrap();
            } else {
                g.patients[0].countdown = 5;
                g.advance(5, false);
            }
            assert_eq!(g.phase, "handoff");
            assert!(!g.early);
            assert_eq!(g.unlocked, 2);
        }
    }

    #[test]
    fn normal_overtime_caps_and_penalizes_unstable_patient() {
        let mut g = day();
        g.now = g.end - 5;
        g.spawn(1);
        g.patients[0].complexity = -92;
        g.patients[0].deterioration = 500.;
        g.advance(15, false);
        assert!(g.overtime);
        g.advance(50, false);
        let mut extended = g.clone();
        extended.exam_overtime = true;
        extended.patients[0].exam_followthrough = true;
        extended.advance(15, false);
        assert_eq!(extended.phase, "game");
        assert_eq!((extended.rating, extended.score), (83, 1083));
        assert_eq!(g.now, 1070);
        g.advance(15, false);
        assert_eq!(g.phase, "handoff");
        assert_eq!((g.now, g.stats.unstable_prognosis), (1080, 1));
        assert_eq!(g.rating, 83);
        assert_eq!(g.score, 1000 + g.rating);
    }

    #[test]
    fn monitor_return_keeps_record_and_cancels_duplicate_visit() {
        let mut g = day();
        g.spawn(0);
        let p = &mut g.patients[0];
        p.status = "discharged".into();
        p.slot.clear();
        p.physical = true;
        p.report = json!({"totalScore":50});
        p.followup = 485;
        p.monitor = json!({"active":true,"dischargedAt":480,"windowMinutes":5,
            "baselineComplexity":-24,"currentComplexity":-24,
            "baselineSeverityTier":1,"currentSeverityTier":1,
            "shouldDeteriorate":true,"deteriorationRatePerMin":4,
            "returnProbability":0.5,"returnRoll":0.0});
        g.advance(5, false);
        g.advance(10, false);
        assert_eq!((g.patients.len(), g.stats.returns), (1, 1));
        let p = &g.patients[0];
        assert_eq!(p.status, "active");
        assert!(p.physical && p.report["totalScore"] == 50);
        assert_eq!(p.complexity, -44);
        assert_eq!((p.visit, p.spawn), (480, 485));
    }

    #[test]
    fn returning_patient_joins_queue_behind_existing_waiters() {
        let mut g = day();
        g.spawn(0);
        let p = &mut g.patients[0];
        p.status = "discharged".into();
        p.slot.clear();
        p.followup = 485;
        p.monitor = json!({"active":true,"dischargedAt":480,"windowMinutes":5,
            "baselineComplexity":-24,"currentComplexity":-24,
            "baselineSeverityTier":1,"currentSeverityTier":1,
            "shouldDeteriorate":true,"deteriorationRatePerMin":4,
            "returnProbability":0.5,"returnRoll":0.0});
        for _ in 0..10 {
            g.spawn(0)
        }
        g.advance(5, false);
        assert_eq!(g.patients.len(), 11);
        assert_eq!(g.patients[0].status, "waiting");
        assert_eq!(g.patients[10].status, "waiting");
        let mut g = Game::load(&serde_json::to_string(&g).unwrap()).unwrap();
        g.patients[1].status = "left".into();
        g.advance(5, false);
        assert_eq!(g.patients[10].slot, "op-01");
        assert_eq!(g.patients[0].status, "waiting");
        g.patients[2].status = "left".into();
        g.advance(5, false);
        assert_eq!(g.patients[0].slot, "op-02");
        assert_eq!((g.patients.len(), g.stats.returns), (11, 1));
    }

    #[test]
    fn followup_waits_for_monitor_expiration() {
        let mut g = day();
        g.spawn(0);
        let p = &mut g.patients[0];
        p.status = "discharged".into();
        p.slot.clear();
        p.followup = 482;
        p.monitor =
            json!({"active":true,"dischargedAt":480,"windowMinutes":5,"shouldDeteriorate":false});
        g.advance(15, false);
        g.advance(15, false);
        assert_eq!(g.patients.len(), 2);
        assert_eq!((g.patients[1].visit, g.patients[1].spawn), (485, 485));
        assert_eq!(g.stats.returns, 0);
    }

    #[test]
    fn ward_only_queue_and_observation_fallback() {
        // 白班门诊 9 位：新患者（含危重/需住院）一律先入门诊，满员候诊不溢出病房。
        let mut g = day();
        for _ in 0..10 {
            g.spawn(1);
        }
        assert_eq!(g.patients[8].slot, "op-09");
        assert_eq!(g.patients[9].status, "waiting");
        assert!(g.free_slot(false, false).is_none());
        assert_eq!(g.free_slot(true, false).as_deref(), Some("wd-01"));
        g.advance(15, false);
        assert_eq!((g.patients[9].wait, g.patients[9].countdown), (15, 0));
        g.patients[2].status = "left".into();
        g.assign_waiting();
        assert_eq!(g.patients[9].slot, "op-03");
        // 夜班急诊留观 4 位：同样先入留观，满员候诊不溢出病房。
        let mut g = Game {
            level: 2,
            now: 1020,
            end: 1920,
            ..day()
        };
        for _ in 0..5 {
            g.spawn(0);
        }
        assert_eq!(g.patients[3].slot, "op-04");
        assert_eq!(g.patients[4].status, "waiting");
        assert!(g.free_slot(false, false).is_none());
        assert_eq!(g.free_slot(true, false).as_deref(), Some("wd-01"));
    }

    #[test]
    fn lunch_and_no_repeated_regular_arrivals() {
        let mut g = day();
        g.now = 690;
        g.schedule_arrival();
        assert_eq!(g.next_arrival, 810);
        g.now = 805;
        g.advance(15, true);
        assert_eq!(g.patients[0].spawn, 810);
        assert!((850..=880).contains(&g.next_arrival));
        for _ in 1..cases().len() {
            g.arrival()
        }
        g.arrival();
        let noncritical = cases().iter().filter(|c| c["critical"] != true).count();
        assert_eq!(g.patients.len(), noncritical + 1);
        assert!(g.patients.iter().all(|p| p.variant == 0));
    }

    #[test]
    fn mistakes_accelerate_progression_and_prevention_blocks_it() {
        let mut g = day();
        // 病例 45 的恶化间隔为 45，转危重阈值为 36。误诊和治疗失误叠加为两倍。
        for _ in 0..3 {
            g.spawn(45)
        }
        g.patients[0].correct = Some(false);
        g.patients[0].outcome = "worsened".into();
        g.patients[2].prevented = true;
        g.advance(20, false);
        assert!(g.patients[0].critical);
        assert_eq!(g.patients[0].countdown, 68); // 18 minutes to convert, two in critical care
        assert!(!g.patients[1].critical);
        g.advance(20, false);
        assert!(!g.patients[1].critical);
        g.patients[0].status = "discharged".into();
        g.advance(40, false);
        assert!(g.patients[1].critical);
        assert!(!g.patients[2].critical);
    }

    #[test]
    fn doctor_fatigue_stops_at_the_actual_patient_failure_boundary() {
        let mut g = day();
        g.doctor.adjust(88, 0, 0, 0); // stress 98
        for _ in 0..2 {
            g.spawn(1);
            let p = g.patients.last_mut().unwrap();
            p.critical = true;
            p.stabilized = false;
            p.countdown = 5;
        }

        g.advance(10, false);

        assert_eq!(g.phase, "fail");
        assert_eq!(g.now, 485, "failure should be resolved at the actual event boundary");
        assert_eq!(g.stats.deaths, 2);
        assert_eq!(serde_json::to_value(&g.doctor).unwrap()["stress"], 99, "only five minutes of work elapsed before failure");
    }

    #[test]
    fn doctor_exhaustion_precedes_patient_events_at_the_same_minute() {
        let mut g = day();
        g.doctor.adjust(89, 0, 0, 0); // stress 99
        g.spawn(1);
        g.patients[0].critical = true;
        g.patients[0].stabilized = false;
        g.patients[0].countdown = 5;

        g.advance(10, false);

        assert_eq!(g.phase, "fail");
        assert_eq!(g.now, 485);
        assert_eq!(serde_json::to_value(&g.doctor).unwrap()["stress"], 100);
        assert_eq!(g.stats.deaths, 1, "the patient and doctor both accrue the elapsed five minutes");
        assert_eq!(g.patients[0].countdown, 0);
    }


    #[test]
    fn doctor_exhaustion_is_timestamped_at_the_five_minute_work_boundary() {
        let mut g = day();
        g.doctor.adjust(89, 0, 0, 0); // stress 99
        g.spawn(1);
        g.patients[0].critical = true;
        g.patients[0].stabilized = false;
        g.patients[0].countdown = 8;

        g.advance(10, false);

        assert_eq!(g.phase, "fail");
        assert_eq!(g.now, 485, "fatigue should be applied at minute five, not at the requested end");
        assert_eq!(g.stats.deaths, 0);
        assert_eq!(g.patients[0].countdown, 3);
    }

    #[test]
    fn night_fatigue_uses_elapsed_work_only_through_event_boundaries() {
        let mut g = Game {
            phase: "game".into(),
            level: 2,
            now: 1020,
            end: 1920,
            ..Game::default()
        };
        g.doctor.adjust(80, 0, 0, 0); // stress 90
        for _ in 0..2 {
            g.spawn(1);
            let p = g.patients.last_mut().unwrap();
            p.critical = true;
            p.stabilized = false;
            p.countdown = 10;
        }

        g.advance(20, false);

        assert_eq!(g.phase, "fail");
        assert_eq!(g.now, 1030);
        assert_eq!(serde_json::to_value(&g.doctor).unwrap()["stress"], 93, "10 minutes add two work units and one night-fatigue unit");
        assert_eq!(g.stats.deaths, 2);
    }
}

#[cfg(test)]
mod deadline_tests;

#[cfg(test)]
mod independent_merge_review {
    use super::*;
    fn fresh() -> Game {
        Game {phase:"game".into(),now:480,end:1020,level:1,department:"psychiatry".into(),mode:"endless".into(),..Game::default()}
    }
    #[test]
    fn return_must_claim_last_bed_before_simultaneous_walkin() {
        let mut g=fresh();
        for _ in 0..g.outpatient_capacity() {g.spawn(0);}
        g.patients[0].status="examining".into(); g.patients[0].slot.clear();
        g.patients[0].pending_exams = vec![PendingExam {id:"tsh".into(),due_at:485}];
        g.next_arrival=485;
        g.apply(&json!({"kind":"standby_until_event"})).unwrap();
        assert_eq!(g.now,485);
        assert_eq!(g.patients.len(),10);
        assert_eq!(g.patients[0].exams.len(),1);
        assert_eq!((&g.patients[0].status, &g.patients[9].status),(&"active".to_string(),&"waiting".to_string()), "return/new slots: {:?}/{:?}", g.patients[0].slot,g.patients[9].slot);
    }

    fn surgery_crossing() -> Game { surgery_crossing_with_diagnosis(true) }

    fn surgery_crossing_with_diagnosis(diagnosed: bool) -> Game {
        let mut g=fresh();
        let i=all_cases().iter().position(|c| surgery_plan(c)["correctId"].is_string()).unwrap();
        g.department=all_cases()[i]["department"].as_str().unwrap().to_owned();
        g.next_arrival=0;
        g.spawn(i);
        let p=&mut g.patients[0];
        p.name="carry-A".into(); p.status="active".into();p.slot="wd-01".into();
        p.critical=false; p.stabilized=false;
        p.surgery_id=surgery_plan(p.data())["correctId"].as_str().unwrap().into();
        p.surgery_until=g.now+20;
        // A previous wrong operation and diagnosis booked before handoff.
        p.wrong_surgeries=1;p.shift_wrong_surgeries=1;g.stats.wrong_surgeries=1;
        if diagnosed {
            p.diagnosis=p.data()["correctDiagnosisId"].as_str().unwrap().into();
            p.correct=Some(true);p.diag_rewarded=true;
            p.current_shift_diagnosis=Some(true);
            g.stats.correct_diagnoses=1;
        }
        g.finish(false);
        g.apply(&json!({"kind":"next"})).unwrap();
        assert_eq!((g.stats.wrong_surgeries,g.stats.correct_diagnoses),(0,0));
        g
    }
    #[test]
    fn carry_correction_must_not_refund_another_patients_wrong_operation() {
        let mut g=surgery_crossing();
        // B actually incurs one wrong operation this shift before A's correction finishes.
        g.patients[1].surgery_until=g.now; g.patients[1].surgery_id=all_surgeries().iter().map(|v|v["id"].as_str().unwrap())
            .find(|id|surgery_plan(g.patients[1].data())["correctId"]!=*id).unwrap().into();
        g.settle_surgery(1);
        assert_eq!(g.stats.wrong_surgeries,1);
        let due=g.patients[0].surgery_until;
        g.advance_to(due,doctor::Activity::Reconfirm,false);
        assert_eq!(g.stats.successful_surgeries,1);
        assert_eq!(g.patients[1].wrong_surgeries,1);
        assert_eq!(g.stats.wrong_surgeries,1,"B's wrong operation is unrelated to A's old operation");
    }
    #[test]
    fn carry_reconfirmation_must_not_earn_second_correct_diagnosis() {
        let mut g=surgery_crossing();
        let due=g.patients[0].surgery_until;
        let id=g.patients[0].diagnosis.clone();
        g.advance_to(due,doctor::Activity::Reconfirm,false);
        g.apply(&json!({"kind":"diagnosis","i":0,"choices":[id]})).unwrap();
        assert_eq!(g.stats.correct_diagnoses,0,"same visit and unchanged previous-shift diagnosis");
    }
    #[test]
    fn exam_only_extension_cannot_start_unrelated_business_after_cap() {
        let mut g=fresh();
        for _ in 0..2 {g.spawn(0);}
        let clock=g.now;
        for p in &mut g.patients {p.critical=false;p.deterioration=9999.;p.progression=9999.;}
        let p=&mut g.patients[0];
        p.status="examining".into();p.slot.clear();
        p.pending_exams=vec![PendingExam{id:"tsh".into(),due_at:clock+80}];
        g.end=clock+5;
        g.advance_to(g.end,doctor::Activity::Reconfirm,false);
        assert_eq!((g.phase.as_str(),g.overtime,g.exam_overtime),("game",false,true));
        g.advance_to(g.end+61,doctor::Activity::Reconfirm,false);
        assert!(g.patients[0].exam_followthrough && !g.patients[1].exam_followthrough);
        let coins=g.coins;
        assert!(g.apply(&json!({"kind":"physical","i":1})).is_err(),"unrelated patient can earn coins for new business at end+61");
        assert_eq!(coins,g.coins);
        g.advance_to(g.end+65,doctor::Activity::Reconfirm,false);
        assert!(g.apply(&json!({"kind":"physical","i":1})).is_err());
        g.advance_to(clock+80,doctor::Activity::Reconfirm,false);
        let after_exam = g.coins;
        g.apply(&json!({"kind":"physical","i":0})).unwrap();
        assert_eq!(g.coins,after_exam+10);
        g.apply(&json!({"kind":"discharge","i":0})).unwrap();
        assert_eq!(g.phase,"handoff");
    }

    #[test]
    fn exam_return_claims_same_minute_death_bed_before_ordinary_waiter() {
        let mut g = fresh();
        for _ in 0..=g.outpatient_capacity() { g.spawn(0); }
        g.patients[0].slot.clear();
        g.patients[0].status = "examining".into();
        g.patients[0].pending_exams = vec![PendingExam{id:"tsh".into(),due_at:485}];
        let mut ordinary = g.patients[0].clone();
        ordinary.status="waiting".into(); ordinary.pending_exams.clear(); ordinary.spawn=479;
        g.patients[9]=ordinary;
        let mut blocker=g.patients[1].clone();
        blocker.slot="op-01".into(); blocker.critical=true; blocker.stabilized=false; blocker.countdown=5;
        g.patients.push(blocker);
        g.advance_to(485,doctor::Activity::Standby,true);
        assert_eq!(g.stats.deaths,1);
        assert_eq!(g.patients[0].slot,"op-01");
        assert_eq!(g.patients[9].status,"waiting");
    }

    #[test]
    fn same_minute_referral_and_exam_both_join_return_queue_before_bed_allocation() {
        let mut g = fresh();
        let referral_case=all_cases().iter().position(|c| c["id"]=="exp_psy_old_carpenter").unwrap();
        g.spawn(referral_case);
        g.patients[0].slot="wd-01".into();
        g.patients[0].admitted=true;
        g.apply(&json!({"kind":"care","i":0,"choices":["assessment"]})).unwrap();
        let due=g.patients[0].pending_referral.as_ref().unwrap().due_at;
        g.spawn(0);
        let exam=&mut g.patients[1];exam.status="examining".into();exam.slot.clear();exam.exam_from_ward=true;
        exam.pending_exams=vec![PendingExam{id:"tsh".into(),due_at:due}];
        // Referral index wins the original queue's tie-breaking rule; exam cannot
        // claim the sole ward vacancy before referral is actually queued.
        for bed in 2..=6 {
            let mut p=g.patients[1].clone();p.pending_exams.clear();
            p.status="active".into();p.slot=format!("wd-{bed:02}");g.patients.push(p);
        }
        for bed in 1..=g.outpatient_capacity() {
            let mut p=g.patients[1].clone();p.pending_exams.clear();
            p.status="active".into();p.slot=format!("op-{bed:02}");g.patients.push(p);
        }
        g.advance_to(due,doctor::Activity::Standby,true);
        assert_eq!(g.now,due);
        assert!(g.patients[0].pending_referral.is_none() && g.patients[1].pending_exams.is_empty());
        assert_eq!(g.patients[0].slot,"wd-01");
        assert_eq!(g.patients[1].status,"waiting");
    }

    #[test]
    fn carried_diagnosis_correction_never_spends_another_visits_credit() {
        let mut g = surgery_crossing();
        g.next_arrival=0;
        let due=g.patients[0].surgery_until;
        g.advance_to(due,doctor::Activity::Reconfirm,false);
        let correct_a=g.patients[0].diagnosis.clone();
        let wrong_a=g.options(&g.patients[0])["diagnosis"].as_array().unwrap().iter().map(|v|v["id"].as_str().unwrap()).find(|id|*id!=correct_a).unwrap().to_owned();
        let correct_b=g.patients[1].data()["correctDiagnosisId"].as_str().unwrap().to_owned();
        g.apply(&json!({"kind":"diagnosis","i":1,"choices":[correct_b]})).unwrap();
        assert_eq!(g.stats.correct_diagnoses,1);
        g.apply(&json!({"kind":"diagnosis","i":0,"choices":[wrong_a]})).unwrap();
        assert_eq!((g.stats.correct_diagnoses,g.stats.wrong_diagnoses),(1,1));
        let coins=g.coins;let combo=g.diag_streak;
        let mut g=Game::load(&serde_json::to_string(&g).unwrap()).unwrap();
        g.apply(&json!({"kind":"diagnosis","i":0,"choices":[correct_a]})).unwrap();
        assert_eq!((g.stats.correct_diagnoses,g.stats.wrong_diagnoses),(1,0));
        assert_eq!((g.coins,g.diag_streak),(coins,combo));
    }

    #[test]
    fn genuinely_undiagnosed_carried_surgery_earns_first_diagnosis_once() {
        let mut pre=surgery_crossing_with_diagnosis(false);
        pre.next_arrival=0;
        let due=pre.patients[0].surgery_until;
        pre.advance_to(due,doctor::Activity::Reconfirm,false);
        let correct=pre.patients[0].data()["correctDiagnosisId"].as_str().unwrap().to_owned();
        let coins=pre.coins;
        for _ in 0..2 {pre.apply(&json!({"kind":"diagnosis","i":0,"choices":[correct]})).unwrap();}
        assert_eq!(pre.stats.correct_diagnoses,1);
        assert_eq!(pre.coins,coins+15);
    }

    #[test]
    fn same_shift_surgery_correction_refunds_only_own_current_wrong_orders() {
        let mut g=surgery_crossing();
        let i=g.patients[0].case;
        g.next_arrival=0;
        g.patients[0].surgery_until=g.now;
        let wrong=all_surgeries().iter().map(|v|v["id"].as_str().unwrap())
            .find(|id|surgery_plan(g.patients[0].data())["correctId"]!=*id).unwrap().to_owned();
        g.patients[0].surgery_id=wrong.clone();
        g.settle_surgery(0);
        g.patients[1].surgery_id=all_surgeries().iter().map(|v|v["id"].as_str().unwrap())
            .find(|id|surgery_plan(g.patients[1].data())["correctId"]!=*id).unwrap().to_owned();
        g.patients[1].surgery_until=g.now;
        g.settle_surgery(1);
        assert_eq!(g.stats.wrong_surgeries,2);
        let mut g=Game::load(&serde_json::to_string(&g).unwrap()).unwrap();
        g.patients[0].surgery_until=g.now;g.patients[0].surgery_id=surgery_plan(&all_cases()[i])["correctId"].as_str().unwrap().to_owned();
        g.settle_surgery(0);
        assert_eq!((g.stats.wrong_surgeries,g.patients[1].wrong_surgeries),(1,1));
        assert_eq!(g.patients[0].wrong_surgeries,0);
        assert_eq!(g.patients[0].surgery_history.len(),2);
    }
}

#[cfg(test)]
mod patient_transition_tests;
