//! Single-period wage assessment coordinator. Research prototype, not legal advice.
//! Only reviewed facts can activate legal screening branches. Review markers are
//! external attestations, not proof that an independent review actually occurred.
use crate::{evidence, procedure, reconcile, Entry, Evidence, Kind, Ledger, Reconciliation, Error};
use crate::evidence::Truth;
use crate::procedure::{Date, Relationship, Stage};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Jurisdiction { Shanghai, Other, Unknown }

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fact<T> {
    Unknown,
    Reported(T),
    Reviewed { value: T, source_id: String },
}
impl<T: Copy> Fact<T> {
    fn reviewed(&self) -> Option<T> {
        match self {
            Self::Reviewed { value, source_id } if !source_id.trim().is_empty() => Some(*value),
            _ => None,
        }
    }
    fn reported_or_reviewed(&self) -> Option<T> {
        match self {
            Self::Unknown => None,
            Self::Reported(v) | Self::Reviewed { value: v, .. } => Some(*v),
        }
    }
}
impl Fact<bool> {
    fn truth(&self) -> Truth {
        match self.reviewed() {
            Some(true) => Truth::Established,
            Some(false) => Truth::Refuted,
            None => Truth::Undetermined,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scope {
    pub case_id: String,
    pub worker_id: String,
    pub payer_id: String,
    pub jurisdiction: Fact<Jurisdiction>,
    pub period_start: Date,
    pub period_end: Date,
    pub as_of: Date,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvidenceItem {
    pub id: String,
    pub relevant: Fact<bool>,
    pub employer_control: Fact<bool>,
    pub status: evidence::RecordStatus,
    pub worker_unable_to_produce: Fact<bool>,
    pub tribunal_order: Fact<bool>,
    pub deadline_nonproduction: Fact<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Input {
    pub scope: Scope,
    /// Single worker, payer and period; one currency and gross/net basis.
    pub common_basis_confirmed: Fact<bool>,
    pub ledger_complete: Fact<bool>,
    pub entries: Vec<Entry>,
    pub procedure_applies: Fact<bool>,
    /// Wage-only prototype. Whether this is legally unpaid labor remuneration.
    pub unpaid_remuneration_category: Fact<bool>,
    pub relationship: Fact<Relationship>,
    pub no_interruption_or_suspension: Fact<bool>,
    pub stage: Fact<Stage>,
    pub writing_difficult: Fact<bool>,
    pub advance_category: Fact<bool>,
    pub rights_obligations_clear: Fact<bool>,
    pub serious_livelihood_impact: Fact<bool>,
    pub evidence_items: Vec<EvidenceItem>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Issue {
    InvalidScope,
    UnsupportedOrUnreviewedJurisdiction,
    CommonBasisUnconfirmed,
    MissingReviewedDue,
    MissingReviewedPayment,
    MissingOrDuplicateEvidenceId,
    LedgerError(Error),
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvidenceResult { pub id: String, pub triage: evidence::Triage }

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    pub schema_version: &'static str,
    pub scope: Scope,
    pub reconciliation: Option<Reconciliation>,
    /// Original normalized entries retained for audit; source IDs are local references.
    pub trace: Vec<Entry>,
    pub evidence: Vec<EvidenceResult>,
    pub procedure: procedure::Screening,
    pub issues: Vec<Issue>,
    /// Full structured input for local audit; do not publish or automatically upload.
    pub input_snapshot: Input,
}

pub fn assess(input: &Input) -> Report {
    let mut issues = Vec::new();
    let s = &input.scope;
    let scope_valid = [&s.case_id, &s.worker_id, &s.payer_id]
        .iter().all(|id| !id.trim().is_empty())
        && s.period_start <= s.period_end && s.period_end <= s.as_of;
    if !scope_valid { issues.push(Issue::InvalidScope); }
    let supported = s.jurisdiction.reviewed() == Some(Jurisdiction::Shanghai);
    if !supported { issues.push(Issue::UnsupportedOrUnreviewedJurisdiction); }
    let applicability = if supported && scope_valid {
        input.procedure_applies.truth()
    } else { Truth::Undetermined };

    // Reported stages may trigger protective review, but not a legal conclusion.
    let stage = input.stage.reported_or_reviewed().unwrap_or(Stage::Unknown);
    let procedure = procedure::screen(&procedure::Context {
        procedure_applies: applicability,
        claim: if input.unpaid_remuneration_category.truth() == Truth::Established {
            procedure::Claim::UnpaidRemuneration
        } else { procedure::Claim::Unclassified },
        relationship: input.relationship.reviewed().unwrap_or(Relationship::Unknown),
        known_infringement_date: None,
        no_interruption_or_suspension: input.no_interruption_or_suspension.truth(),
        as_of: s.as_of,
        stage,
        writing_difficult: input.writing_difficult.truth(),
        advance_category: input.advance_category.truth(),
        rights_obligations_clear: input.rights_obligations_clear.truth(),
        serious_livelihood_impact: input.serious_livelihood_impact.truth(),
    });

    let mut ids = BTreeMap::new();
    for item in &input.evidence_items { *ids.entry(item.id.as_str()).or_insert(0usize) += 1; }
    let mut evidence = Vec::new();
    for item in &input.evidence_items {
        if item.id.trim().is_empty() || ids.get(item.id.as_str()) != Some(&1) {
            if !issues.contains(&Issue::MissingOrDuplicateEvidenceId) {
                issues.push(Issue::MissingOrDuplicateEvidenceId);
            }
            continue;
        }
        let context = evidence::Context {
            claim: evidence::Claim::Wage,
            procedure_applies: applicability,
            relevant: item.relevant.truth(),
            employer_control: item.employer_control.truth(),
            record_status: item.status,
            worker_unable_to_produce: item.worker_unable_to_produce.truth(),
            tribunal_order: item.tribunal_order.truth(),
            deadline_nonproduction: item.deadline_nonproduction.truth(),
            overtime_initial_evidence: Truth::Undetermined,
        };
        evidence.push(EvidenceResult { id: item.id.clone(), triage: evidence::triage(&context) });
    }
    // A reviewed explicit zero is required when nothing was paid. Absence is not zero.
    let has = |kind| input.entries.iter().any(|e| e.kind == kind && e.evidence == Evidence::Verified);
    let due = has(Kind::Due);
    let paid = has(Kind::Payment);
    if !due { issues.push(Issue::MissingReviewedDue); }
    if !paid { issues.push(Issue::MissingReviewedPayment); }
    let basis = input.common_basis_confirmed.truth() == Truth::Established;
    if !basis { issues.push(Issue::CommonBasisUnconfirmed); }
    let reconciliation = if scope_valid && basis {
        let ledger = Ledger {
            scope: s.case_id.clone(),
            completeness_confirmed: input.ledger_complete.truth() == Truth::Established && due && paid,
            entries: input.entries.clone(),
        };
        match reconcile(&ledger) {
            Ok(r) => Some(r),
            Err(e) => { issues.push(Issue::LedgerError(e)); None }
        }
    } else { None };

    Report { schema_version: "0.1", scope: s.clone(), reconciliation,
        trace: input.entries.clone(), evidence, procedure, issues, input_snapshot: input.clone() }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn reviewed<T>(value: T) -> Fact<T> {
        Fact::Reviewed { value, source_id: "synthetic-review".into() }
    }
    fn d(y:u16,m:u8,day:u8)->Date { Date::new(y,m,day).unwrap() }
    fn entry(id:&str,kind:Kind,fen:i64)->Entry {
        Entry { id:id.into(), kind, fen, evidence:Evidence::Verified, source:"synthetic-entry".into() }
    }
    fn baseline()->Input {
        Input { scope:Scope{case_id:"case".into(),worker_id:"worker".into(),payer_id:"payer".into(),
            jurisdiction:reviewed(Jurisdiction::Shanghai),period_start:d(2026,10,1),
            period_end:d(2026,10,31),as_of:d(2026,12,10)},
            common_basis_confirmed:reviewed(true), ledger_complete:reviewed(true),
            entries:vec![entry("due",Kind::Due,600_000),entry("paid",Kind::Payment,300_000)],
            procedure_applies:reviewed(true),unpaid_remuneration_category:reviewed(true),
            relationship:reviewed(Relationship::Ongoing), no_interruption_or_suspension:Fact::Unknown,
            stage:Fact::Reported(Stage::BeforeArbitration),writing_difficult:Fact::Unknown,
            advance_category:Fact::Unknown,rights_obligations_clear:Fact::Unknown,
            serious_livelihood_impact:Fact::Unknown,evidence_items:vec![] }
    }
    fn missing_record()->EvidenceItem {
        EvidenceItem { id:"attendance".into(),relevant:reviewed(true),employer_control:reviewed(true),
            status:evidence::RecordStatus::Missing,worker_unable_to_produce:reviewed(true),
            tribunal_order:Fact::Unknown,deadline_nonproduction:Fact::Unknown }
    }
    #[test] fn integrated_wage_and_procedure() {
        let mut i=baseline(); i.evidence_items.push(missing_record());
        let r=assess(&i);
        assert_eq!(r.reconciliation.unwrap().final_difference_fen,Some(300_000));
        assert_eq!(r.procedure.limitation,procedure::Limitation::OngoingWageException);
        assert!(r.evidence[0].triage.actions.contains(&evidence::Action::ConsiderRequestForEmployerRecords));
        assert_eq!(r.input_snapshot,i);
    }
    #[test] fn missing_payment_not_zero() {
        let mut i=baseline();i.entries.pop();
        let r=assess(&i);
        assert_eq!(r.reconciliation.unwrap().final_difference_fen,None);
        assert!(r.issues.contains(&Issue::MissingReviewedPayment));
    }
    #[test] fn reviewed_zero_payment_supported() {
        let mut i=baseline();i.entries[1].fen=0;
        assert_eq!(assess(&i).reconciliation.unwrap().final_difference_fen,Some(600_000));
    }
    #[test] fn unreviewed_completeness_abstains() {
        let mut i=baseline();i.ledger_complete=Fact::Reported(true);
        assert_eq!(assess(&i).reconciliation.unwrap().final_difference_fen,None);
    }
    #[test] fn mixed_basis_suppresses_arithmetic() {
        let mut i=baseline();i.common_basis_confirmed=Fact::Unknown;
        let r=assess(&i);
        assert!(r.reconciliation.is_none());
        assert!(r.issues.contains(&Issue::CommonBasisUnconfirmed));
    }
    #[test] fn reported_applicability_not_established() {
        let mut i=baseline();i.procedure_applies=Fact::Reported(true);
        assert_eq!(assess(&i).procedure.limitation,procedure::Limitation::ReviewApplicability);
    }
    #[test] fn blank_review_source_not_accepted() {
        let mut i=baseline();i.procedure_applies=Fact::Reviewed{value:true,source_id:" ".into()};
        assert_eq!(assess(&i).procedure.limitation,procedure::Limitation::ReviewApplicability);
    }
    #[test] fn unknown_region_does_not_suppress_urgent_award_review() {
        let mut i=baseline();i.scope.jurisdiction=Fact::Unknown;i.stage=Fact::Reported(Stage::AwardReceived);
        let r=assess(&i);
        assert!(r.issues.contains(&Issue::UnsupportedOrUnreviewedJurisdiction));
        assert!(r.procedure.actions.contains(&procedure::Action::ReviewAwardServiceAndChallengeDeadlineImmediately));
        assert_eq!(r.procedure.limitation,procedure::Limitation::ReviewApplicability);
    }
    #[test] fn bad_ledger_does_not_suppress_urgent_review() {
        let mut i=baseline();i.entries.push(i.entries[0].clone());i.stage=Fact::Reported(Stage::AwardReceived);
        let r=assess(&i);
        assert!(r.reconciliation.is_none());
        assert!(r.issues.iter().any(|x|matches!(x,Issue::LedgerError(Error::DuplicateId(_)))));
        assert!(r.procedure.actions.contains(&procedure::Action::ReviewAwardServiceAndChallengeDeadlineImmediately));
    }
    #[test] fn repeated_evidence_ids_flagged() {
        let mut i=baseline();i.evidence_items=vec![missing_record(),missing_record()];
        let r=assess(&i);
        assert!(r.evidence.is_empty());
        assert!(r.issues.contains(&Issue::MissingOrDuplicateEvidenceId));
    }
    #[test] fn future_period_rejected() {
        let mut i=baseline();i.scope.period_end=d(2027,1,1);
        let r=assess(&i);
        assert!(r.reconciliation.is_none());
        assert!(r.issues.contains(&Issue::InvalidScope));
    }
    #[test] fn reported_control_only_is_not_proof() {
        let mut i=baseline();let mut e=missing_record();e.employer_control=Fact::Reported(true);
        i.evidence_items.push(e);
        assert_eq!(assess(&i).evidence[0].triage.possible_production_issue,Truth::Undetermined);
    }
}
