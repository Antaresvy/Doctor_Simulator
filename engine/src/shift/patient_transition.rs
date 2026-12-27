//! Patient lifecycle transitions. The timeline owns when each event occurs;
//! this module is the single writer of terminal patient state and death ledgers.
use super::*;

impl Game {
    /// Record one live-to-dead transition. Callers have already determined that
    /// the critical clock expired. Keep notification order, simultaneous-event
    /// scheduling, failure thresholds, refresh, and bed assignment with the
    /// current-clock and elapsed-minute coordinators.
    pub(super) fn record_patient_death(&mut self, i: usize) -> bool {
        let p = &mut self.patients[i];
        if !matches!(p.status.as_str(), "active" | "waiting" | "examining" | "referring") {
            return false;
        }
        p.status = "deceased".into();
        p.countdown = 0;
        p.clear_pending_after_death();
        self.stats.deaths += 1;
        if self.mode == "endless" {
            self.endless_deaths += 1;
        }
        true
    }
}

impl Patient {
    pub(super) fn cancel_surgery(&mut self) {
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

}
