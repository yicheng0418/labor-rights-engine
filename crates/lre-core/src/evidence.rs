//! Three-valued evidence triage. No adjudication or automatic adverse inference.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Truth { Established, Refuted, Undetermined }

impl Truth {
    pub fn and(self, other: Self) -> Self {
        match (self, other) {
            (Self::Refuted, _) | (_, Self::Refuted) => Self::Refuted,
            (Self::Established, Self::Established) => Self::Established,
            _ => Self::Undetermined,
        }
    }
    pub fn or(self, other: Self) -> Self {
        match (self, other) {
            (Self::Established, _) | (_, Self::Established) => Self::Established,
            (Self::Refuted, Self::Refuted) => Self::Refuted,
            _ => Self::Undetermined,
        }
    }
    pub fn negate(self) -> Self {
        match self {
            Self::Established => Self::Refuted,
            Self::Refuted => Self::Established,
            Self::Undetermined => Self::Undetermined,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Claim { Wage, Overtime, Other }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordStatus { Available, Missing, Disputed }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    PreserveAvailableRecords,
    ClarifyConflict,
    IdentifyRecordHolderAndRelevance,
    GatherInitialOvertimeEvidence,
    ConsiderRequestForEmployerRecords,
    FlagPossibleAdverseConsequenceForReview,
    VerifyApplicableProcedure,
    SeekTimelyProfessionalReview,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Context {
    pub claim: Claim,
    /// Applicability of CN labor-dispute procedure externally reviewed.
    pub procedure_applies: Truth,
    /// Relevance of the specific record to this claim.
    pub relevant: Truth,
    /// Proof that the specific record is controlled by the employer.
    pub employer_control: Truth,
    pub record_status: RecordStatus,
    /// Whether worker cannot provide the relevant record.
    pub worker_unable_to_produce: Truth,
    /// Whether an arbitral tribunal required production by a deadline.
    pub tribunal_order: Truth,
    /// Nonproduction by that deadline, not merely a private request refusal.
    pub deadline_nonproduction: Truth,
    /// Worker has initial evidence of overtime work (not necessarily conclusive).
    pub overtime_initial_evidence: Truth,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Triage {
    pub actions: Vec<Action>,
    /// Potential procedural issue, never a finding of liability or amount.
    pub possible_production_issue: Truth,
    pub possible_adverse_consequence: Truth,
    pub references: Vec<&'static str>,
}

pub const ARBITRATION_LAW: &str =
    "https://rsj.sh.gov.cn/tgjfl_17254/20200617/t0035_1388236.html";
pub const JUDICIAL_INTERPRETATION_I: &str =
    "https://www.court.gov.cn/zixun/xiangqing/282121.html";

pub fn triage(c: &Context) -> Triage {
    use Action::*;
    let mut actions = vec![PreserveAvailableRecords, SeekTimelyProfessionalReview];
    let mut references = vec![ARBITRATION_LAW];
    if c.record_status == RecordStatus::Disputed { actions.push(ClarifyConflict); }
    if c.procedure_applies != Truth::Established { actions.push(VerifyApplicableProcedure); }
    if c.claim == Claim::Overtime {
        references.push(JUDICIAL_INTERPRETATION_I);
        if c.overtime_initial_evidence != Truth::Established {
            actions.push(GatherInitialOvertimeEvidence);
        }
    }
    // Article 39 pathway, intentionally narrower than all Article 6 situations.
    let unavailable = match c.record_status {
        RecordStatus::Available => Truth::Refuted,
        RecordStatus::Missing => Truth::Established,
        RecordStatus::Disputed => Truth::Undetermined,
    };
    let production = c.procedure_applies.and(c.relevant).and(c.employer_control)
        .and(c.worker_unable_to_produce).and(unavailable);
    if production == Truth::Established {
        actions.push(ConsiderRequestForEmployerRecords);
    } else if c.record_status != RecordStatus::Available &&
        c.relevant != Truth::Refuted && c.procedure_applies != Truth::Refuted {
        actions.push(IdentifyRecordHolderAndRelevance);
    }
    let adverse = production.and(c.tribunal_order).and(c.deadline_nonproduction);
    if adverse == Truth::Established {
        actions.push(FlagPossibleAdverseConsequenceForReview);
    }
    Triage { actions, possible_production_issue: production,
        possible_adverse_consequence: adverse, references }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Truth::*;
    fn baseline() -> Context {
        Context { claim: Claim::Wage, procedure_applies: Established, relevant: Established,
            employer_control: Established, record_status: RecordStatus::Missing,
            worker_unable_to_produce: Established, tribunal_order: Undetermined,
            deadline_nonproduction: Undetermined, overtime_initial_evidence: Undetermined }
    }
    #[test]
    fn three_valued_tables() {
        let vals = [Established, Refuted, Undetermined];
        let and = [[Established, Refuted, Undetermined],
            [Refuted, Refuted, Refuted], [Undetermined, Refuted, Undetermined]];
        let or = [[Established, Established, Established],
            [Established, Refuted, Undetermined], [Established, Undetermined, Undetermined]];
        for (i, a) in vals.iter().enumerate() {
            for (j, b) in vals.iter().enumerate() {
                assert_eq!(a.and(*b), and[i][j]); assert_eq!(a.or(*b), or[i][j]);
            }
            assert_eq!(a.negate().negate(), *a);
        }
        assert_eq!(Undetermined.negate(), Undetermined);
    }
    #[test]
    fn missing_employer_record_suggests_request_not_liability() {
        let r = triage(&baseline());
        assert!(r.actions.contains(&Action::ConsiderRequestForEmployerRecords));
        assert_eq!(r.possible_adverse_consequence, Undetermined);
    }
    #[test]
    fn unknown_control_requires_clarification() {
        let mut c = baseline(); c.employer_control = Undetermined;
        let r = triage(&c);
        assert!(r.actions.contains(&Action::IdentifyRecordHolderAndRelevance));
        assert!(!r.actions.contains(&Action::ConsiderRequestForEmployerRecords));
    }
    #[test]
    fn private_refusal_not_tribunal_nonproduction() {
        let mut c = baseline(); c.tribunal_order = Refuted; c.deadline_nonproduction = Established;
        assert_eq!(triage(&c).possible_adverse_consequence, Refuted);
    }
    #[test]
    fn tribunal_nonproduction_flags_review_only() {
        let mut c = baseline(); c.tribunal_order = Established; c.deadline_nonproduction = Established;
        assert!(triage(&c).actions.contains(&Action::FlagPossibleAdverseConsequenceForReview));
    }
    #[test]
    fn overtime_initial_evidence_not_skipped() {
        let mut c = baseline(); c.claim = Claim::Overtime;
        assert!(triage(&c).actions.contains(&Action::GatherInitialOvertimeEvidence));
    }
    #[test]
    fn uncertain_jurisdiction_never_asserts_production_issue() {
        let mut c = baseline(); c.procedure_applies = Undetermined;
        assert_eq!(triage(&c).possible_production_issue, Undetermined);
        assert!(triage(&c).actions.contains(&Action::VerifyApplicableProcedure));
    }
    #[test]
    fn available_record_not_missing() {
        let mut c = baseline(); c.record_status = RecordStatus::Available;
        assert_eq!(triage(&c).possible_production_issue, Refuted);
    }
    #[test]
    fn disputed_record_not_false() {
        let mut c = baseline(); c.record_status = RecordStatus::Disputed;
        assert_eq!(triage(&c).possible_production_issue, Undetermined);
        assert!(triage(&c).actions.contains(&Action::ClarifyConflict));
    }
}
