//! Wage reconciliation and evidence triage. Does not decide legal entitlement or liability.
#![forbid(unsafe_code)]
pub mod evidence;
pub mod procedure;
pub mod assessment;
pub mod shield;
pub mod penalty;
pub mod feasibility;
pub mod cohort;
pub mod shield_workflow;
pub mod fact_registry;
pub mod fact_session;
pub mod expose;
pub mod expose_graph;
pub mod remedy;
pub mod expose_cohort;
use std::collections::BTreeSet;

/// All amounts in CNY fen; one input covers one worker, payer and pay period.
/// Gross amounts must be normalized to the same basis before entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind { Due, Payment, LawfulDeduction }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Evidence { Verified, Disputed, Missing }

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub id: String,
    pub kind: Kind,
    pub fen: i64,
    pub evidence: Evidence,
    /// Source identifier, not raw personal data.
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ledger {
    pub scope: String,
    /// An external reviewer attests that required categories are complete.
    pub completeness_confirmed: bool,
    pub entries: Vec<Entry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    EmptyScope, InvalidEntry(String), DuplicateId(String), Overflow,
    DeductionsExceedDue,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reconciliation {
    pub verified_due_fen: i64,
    pub verified_paid_fen: i64,
    pub verified_deductions_fen: i64,
    /// Verified partial subtotal; not a lower bound or enforceable claim.
    pub partial_difference_fen: i64,
    /// Only populated when completeness is confirmed and no entries are unresolved.
    pub final_difference_fen: Option<i64>,
    pub unresolved_ids: Vec<String>,
    pub verified_ids: Vec<String>,
}

pub fn reconcile(ledger: &Ledger) -> Result<Reconciliation, Error> {
    if ledger.scope.trim().is_empty() { return Err(Error::EmptyScope); }
    let (mut due, mut paid, mut deductions) = (0_i64, 0_i64, 0_i64);
    let mut seen = BTreeSet::new();
    let mut unresolved = Vec::new();
    let mut verified = Vec::new();
    for e in &ledger.entries {
        if e.id.trim().is_empty() || e.fen < 0 ||
            (e.evidence == Evidence::Verified && e.source.trim().is_empty()) {
            return Err(Error::InvalidEntry(e.id.clone()));
        }
        if !seen.insert(e.id.as_str()) { return Err(Error::DuplicateId(e.id.clone())); }
        if e.evidence != Evidence::Verified {
            unresolved.push(e.id.clone());
            continue;
        }
        let total = match e.kind {
            Kind::Due => &mut due,
            Kind::Payment => &mut paid,
            Kind::LawfulDeduction => &mut deductions,
        };
        *total = total.checked_add(e.fen).ok_or(Error::Overflow)?;
        verified.push(e.id.clone());
    }
    let complete = ledger.completeness_confirmed && unresolved.is_empty()
        && !verified.is_empty();
    if complete && deductions > due { return Err(Error::DeductionsExceedDue); }
    let partial = due.checked_sub(deductions).and_then(|v| v.checked_sub(paid))
        .ok_or(Error::Overflow)?;
    Ok(Reconciliation {
        verified_due_fen: due,
        verified_paid_fen: paid,
        verified_deductions_fen: deductions,
        partial_difference_fen: partial,
        final_difference_fen: if complete { Some(partial) } else { None },
        unresolved_ids: unresolved,
        verified_ids: verified,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn entry(id: &str, kind: Kind, fen: i64, evidence: Evidence) -> Entry {
        Entry { id: id.into(), kind, fen, evidence, source: "synthetic fixture".into() }
    }
    fn ledger(entries: Vec<Entry>) -> Ledger {
        Ledger { scope: "synthetic worker/payer/period".into(), completeness_confirmed: true, entries }
    }
    #[test]
    fn unpaid_balance() {
        let l = ledger(vec![entry("w", Kind::Due, 500_000, Evidence::Verified),
            entry("p", Kind::Payment, 380_000, Evidence::Verified),
            entry("d", Kind::LawfulDeduction, 20_000, Evidence::Verified)]);
        assert_eq!(reconcile(&l).unwrap().final_difference_fen, Some(100_000));
    }
    #[test]
    fn missing_evidence_abstains() {
        let l = ledger(vec![entry("w", Kind::Due, 500_000, Evidence::Verified),
            entry("p", Kind::Payment, 380_000, Evidence::Missing)]);
        assert_eq!(reconcile(&l).unwrap().final_difference_fen, None);
    }
    #[test]
    fn incomplete_ledger_abstains() {
        let mut l = ledger(vec![entry("w", Kind::Due, 100, Evidence::Verified)]);
        l.completeness_confirmed = false;
        assert_eq!(reconcile(&l).unwrap().final_difference_fen, None);
    }
    #[test]
    fn duplicate_ids_rejected() {
        let e = entry("w", Kind::Due, 100, Evidence::Verified);
        assert!(matches!(reconcile(&ledger(vec![e.clone(), e])), Err(Error::DuplicateId(_))));
    }
    #[test]
    fn overpayment_not_silently_clamped() {
        let l = ledger(vec![entry("w", Kind::Due, 100, Evidence::Verified),
            entry("p", Kind::Payment, 120, Evidence::Verified)]);
        assert_eq!(reconcile(&l).unwrap().final_difference_fen, Some(-20));
    }
    #[test]
    fn overflow_rejected() {
        let l = ledger(vec![entry("a", Kind::Due, i64::MAX, Evidence::Verified),
            entry("b", Kind::Due, 1, Evidence::Verified)]);
        assert_eq!(reconcile(&l), Err(Error::Overflow));
    }
    #[test]
    fn empty_ledger_abstains() {
        assert_eq!(reconcile(&ledger(vec![])).unwrap().final_difference_fen, None);
    }
    #[test]
    fn deduction_exceeds_due_rejected() {
        let l = ledger(vec![entry("a", Kind::Due, 100, Evidence::Verified),
            entry("b", Kind::LawfulDeduction, 101, Evidence::Verified)]);
        assert_eq!(reconcile(&l), Err(Error::DeductionsExceedDue));
    }
}
