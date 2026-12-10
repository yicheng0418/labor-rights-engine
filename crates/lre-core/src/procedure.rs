//! Conservative CN labor dispute procedure screening; not a legal deadline calculator.
use crate::evidence::Truth;

pub const SOURCE: &str = "https://chinajob.mohrss.gov.cn/h5/c/2022-07-15/356212.shtml";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Date { year: u16, month: u8, day: u8 }
fn days(y: u16, m: u8) -> u8 {
    match m {
        1|3|5|7|8|10|12 => 31,
        4|6|9|11 => 30,
        2 if y % 4 == 0 && (y % 100 != 0 || y % 400 == 0) => 29,
        2 => 28, _ => 0,
    }
}
impl Date {
    pub fn new(year: u16, month: u8, day: u8) -> Option<Self> {
        if year == 0 || year > 9999 || day == 0 || day > days(year, month) { return None; }
        Some(Self {year, month, day})
    }
    pub fn parts(self) -> (u16,u8,u8) { (self.year,self.month,self.day) }
    /// Calendar reference only; no holiday extension or procedural adjustment.
    pub fn anniversary(self) -> Option<Self> {
        let y = self.year.checked_add(1)?;
        Self::new(y,self.month,self.day.min(days(y,self.month)))
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Relationship { Ongoing, Ended(Date), Unknown }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Claim { UnpaidRemuneration, OtherLaborDispute, Unclassified }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage { BeforeArbitration, ArbitrationPending, AwardReceived, EffectiveInstrumentUnpaid, Unknown }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Limitation {
    ReviewApplicability,
    OngoingWageException,
    MissingStartDate,
    ReviewInterruptionOrSuspension,
    InconsistentDates,
    BaselineReference { anniversary: Date, reached_or_passed: bool },
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Context {
    pub procedure_applies: Truth,
    pub claim: Claim,
    pub relationship: Relationship,
    pub known_infringement_date: Option<Date>,
    /// Established means qualified review confirms neither event affects the calculation.
    pub no_interruption_or_suspension: Truth,
    pub as_of: Date,
    pub stage: Stage,
    pub writing_difficult: Truth,
    /// Independent review of art.44 eligible claim category.
    pub advance_category: Truth,
    pub rights_obligations_clear: Truth,
    pub serious_livelihood_impact: Truth,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    SeekPromptProfessionalReview,
    VerifyProcedureApplicability,
    PreserveClaimAndDateEvidence,
    VerifyJurisdictionAndFiling,
    ExplainArbitrationFeeFree,
    ExplainOralApplication,
    ReviewInterruptionSuspension,
    ReviewAdvanceExecutionApplication,
    ReviewAwardServiceAndChallengeDeadlineImmediately,
    ReviewEnforcementOfEffectiveInstrument,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Screening { pub limitation: Limitation, pub actions: Vec<Action> }

pub fn limitation(c: &Context) -> Limitation {
    use Limitation::*;
    if c.procedure_applies != Truth::Established || c.claim == Claim::Unclassified {
        return ReviewApplicability;
    }
    if matches!(c.relationship, Relationship::Ended(d) if d > c.as_of)
        || matches!(c.known_infringement_date, Some(d) if d > c.as_of) {
        return InconsistentDates;
    }
    let anchor = match (c.claim, c.relationship) {
        (Claim::UnpaidRemuneration, Relationship::Ongoing) => return OngoingWageException,
        (Claim::UnpaidRemuneration, Relationship::Ended(d)) => Some(d),
        (Claim::UnpaidRemuneration, Relationship::Unknown) => None,
        (Claim::OtherLaborDispute, _) => c.known_infringement_date,
        (Claim::Unclassified, _) => None,
    };
    if c.no_interruption_or_suspension != Truth::Established {
        return ReviewInterruptionOrSuspension;
    }
    match anchor.and_then(Date::anniversary) {
        Some(d) => BaselineReference { anniversary: d, reached_or_passed: c.as_of >= d },
        None => MissingStartDate,
    }
}

pub fn screen(c: &Context) -> Screening {
    use Action::*;
    let limit = limitation(c);
    let mut actions = vec![SeekPromptProfessionalReview, PreserveClaimAndDateEvidence];
    if c.procedure_applies != Truth::Established { actions.push(VerifyProcedureApplicability); }
    if limit == Limitation::ReviewInterruptionOrSuspension { actions.push(ReviewInterruptionSuspension); }
    if c.procedure_applies == Truth::Established {
        actions.push(ExplainArbitrationFeeFree);
        if c.stage == Stage::BeforeArbitration {
            actions.push(VerifyJurisdictionAndFiling);
            if c.writing_difficult == Truth::Established { actions.push(ExplainOralApplication); }
        }
        if c.stage == Stage::ArbitrationPending &&
            c.advance_category.and(c.rights_obligations_clear).and(c.serious_livelihood_impact) == Truth::Established {
            actions.push(ReviewAdvanceExecutionApplication);
        }
    }
    // Never suppress an urgent award or execution review due to unverified applicability.
    if c.stage == Stage::AwardReceived { actions.push(ReviewAwardServiceAndChallengeDeadlineImmediately); }
    if c.stage == Stage::EffectiveInstrumentUnpaid { actions.push(ReviewEnforcementOfEffectiveInstrument); }
    Screening { limitation: limit, actions }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Truth::*;
    fn d(y:u16,m:u8,d:u8)->Date { Date::new(y,m,d).unwrap() }
    fn baseline()->Context {
        Context { procedure_applies: Established, claim: Claim::UnpaidRemuneration,
          relationship: Relationship::Ended(d(2025,12,10)), known_infringement_date: Some(d(2024,1,1)),
          no_interruption_or_suspension: Established, as_of:d(2026,12,10),
          stage:Stage::BeforeArbitration, writing_difficult:Undetermined,
          advance_category:Undetermined, rights_obligations_clear:Undetermined,
          serious_livelihood_impact:Undetermined }
    }
    #[test] fn ongoing_wage_exception() {
        let mut c=baseline(); c.relationship=Relationship::Ongoing;
        assert_eq!(limitation(&c),Limitation::OngoingWageException);
    }
    #[test] fn ended_wages_anchor_to_end() {
        assert_eq!(limitation(&baseline()),Limitation::BaselineReference{anniversary:d(2026,12,10),reached_or_passed:true});
    }
    #[test] fn general_dispute_uses_knowledge() {
        let mut c=baseline(); c.claim=Claim::OtherLaborDispute;
        assert_eq!(limitation(&c),Limitation::BaselineReference{anniversary:d(2025,1,1),reached_or_passed:true});
    }
    #[test] fn no_false_assurance_before_reference() {
        let mut c=baseline(); c.as_of=d(2026,12,9);
        assert_eq!(limitation(&c),Limitation::BaselineReference{anniversary:d(2026,12,10),reached_or_passed:false});
        assert!(screen(&c).actions.contains(&Action::SeekPromptProfessionalReview));
    }
    #[test] fn unverified_events_abstain() {
        let mut c=baseline(); c.no_interruption_or_suspension=Undetermined;
        assert_eq!(limitation(&c),Limitation::ReviewInterruptionOrSuspension);
    }
    #[test] fn unknown_relationship_abstains() {
        let mut c=baseline(); c.relationship=Relationship::Unknown;
        assert_eq!(limitation(&c),Limitation::MissingStartDate);
    }
    #[test] fn future_date_rejected() {
        let mut c=baseline(); c.relationship=Relationship::Ended(d(2027,1,1));
        assert_eq!(limitation(&c),Limitation::InconsistentDates);
    }
    #[test] fn leap_and_invalid_dates() {
        assert_eq!(d(2024,2,29).anniversary(),Some(d(2025,2,28)));
        assert!(Date::new(1900,2,29).is_none());
        assert!(Date::new(2000,2,29).is_some());
        assert!(Date::new(2026,13,1).is_none());
        assert!(d(9999,1,1).anniversary().is_none());
    }
    #[test] fn oral_application_and_fee_free() {
        let mut c=baseline(); c.writing_difficult=Established;
        let r=screen(&c);
        assert!(r.actions.contains(&Action::ExplainOralApplication));
        assert!(r.actions.contains(&Action::ExplainArbitrationFeeFree));
    }
    #[test] fn advance_execution_conditions() {
        let mut c=baseline(); c.stage=Stage::ArbitrationPending;
        c.advance_category=Established; c.rights_obligations_clear=Established;
        assert!(!screen(&c).actions.contains(&Action::ReviewAdvanceExecutionApplication));
        c.serious_livelihood_impact=Established;
        assert!(screen(&c).actions.contains(&Action::ReviewAdvanceExecutionApplication));
    }
    #[test] fn award_stage_urgent_even_if_uncertain() {
        let mut c=baseline(); c.stage=Stage::AwardReceived; c.procedure_applies=Undetermined;
        assert!(screen(&c).actions.contains(&Action::ReviewAwardServiceAndChallengeDeadlineImmediately));
        assert_eq!(limitation(&c),Limitation::ReviewApplicability);
    }
    #[test] fn effective_instrument_unpaid() {
        let mut c=baseline(); c.stage=Stage::EffectiveInstrumentUnpaid;
        assert!(screen(&c).actions.contains(&Action::ReviewEnforcementOfEffectiveInstrument));
    }
}
