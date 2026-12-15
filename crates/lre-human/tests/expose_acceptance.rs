//! EXPOSE-006A: shared synthetic fixture and cross-crate acceptance tests.
//! No external evidence, human reviewers, real payments, or public release.
use lre_core::{cohort::Mode,expose as e,expose_graph as g,remedy as r,expose_cohort as c,procedure::Date,shield::Confirmation};
use lre_human::{Check,expose_investigation as inv,expose_report as rep};
fn d(n:u8)->Date{Date::new(2026,12,n).unwrap()}
fn ok()->Confirmation{Confirmation::Confirmed{source:"fixture".into()}}
fn f<T>(value:T)->e::Fact<T>{e::Fact::Reviewed{value,source:"fixture".into()}}
fn event(j:usize,id:&str,k:g::Kind,day:u8,from:&str,to:&str)->g::Event{
    g::Event{id:id.into(),kind:k,identity:f(format!("e{j}-{id}")),date:f(d(day)),
        parties:f(g::Parties{from:from.into(),to:to.into()}),actual_cash_fen:e::Fact::Unknown,refund_of:e::Fact::Unknown}
}
fn link(id:&str)->g::Link{g::Link{from_event:id.into(),to_event:"fee".into(),relation:g::Relation::Concerns,review:ok()}}
fn row(j:usize)->c::Row{
    let w=format!("participant-{j}");let case_id=format!("case-{j}");
    let target=1_000_000+(j%3) as i64*100_000;
    let receipt=if j%2==0{target}else{target/5};
    let mut fee=event(j,"fee",g::Kind::Fee,2,&w,"B");fee.actual_cash_fen=f(2_000_000);
    let mut refund=event(j,"refund",g::Kind::Refund,12,"B",&w);refund.actual_cash_fen=f(receipt);refund.refund_of=f("fee".into());
    let events=vec![event(j,"ad",g::Kind::Advertisement,1,"A",&w),fee,event(j,"contract",g::Kind::Contract,4,"C",&w),
        event(j,"submit",g::Kind::Complaint,6,&w,"D"),event(j,"decision",g::Kind::Decision,10,"D",&w),
        event(j,"close",g::Kind::Decision,13,"D",&w),refund];
    let track=r::Track{id:"track".into(),canonical_id:f(format!("track-{j}")),channel:r::Channel::Civil,
        milestones:vec![r::Milestone{event_id:"submit".into(),stage:r::Stage::Submitted,membership:ok()},
            r::Milestone{event_id:"decision".into(),stage:r::Stage::Decision,membership:ok()},
            r::Milestone{event_id:"close".into(),stage:r::Stage::Closed,membership:ok()}],
        current:f(r::Stage::Closed),current_event_id:Some("close".into())};
    let salary=|fen|e::MonthlyBase{fen,basis:e::Basis::Gross,standard_minutes:9600};
    let ctx=e::Input{mode:Mode::Synthetic,case_id:case_id.clone(),start:d(1),as_of:d(15),
        subjects:e::Subjects{recruiter:f("A".into()),fee_recipient:f("B".into()),contract_party:f("C".into()),actual_employer:f("C".into())},
        fee:f(e::Payment{id:"fee".into(),recipient:"B".into(),amount_fen:2_000_000,date:d(2)}),
        refunds:vec![e::Refund{id:"refund".into(),original_payment_id:"fee".into(),amount_fen:receipt,date:d(12),attribution:ok(),receipt:ok()}],
        refund_inventory:ok(),promised_base:f(salary(800_000)),contract_base:f(salary(if j%2==0{400_000}else{800_000})),
        comparable_terms:ok(),service_delivered:f(j%2==1),recruitment_authorized:e::Fact::Unknown};
    c::Row{participant_key:w.clone(),consent:ok(),withdrawn:false,identity_and_selection:ok(),
        remedy:r::Input{graph:g::Input{mode:Mode::Synthetic,case_id,revision:1,funding_party:w,start:d(1),as_of:d(15),
            events,links:vec![link("contract"),link("submit"),link("decision"),link("close")],fee_inventory:ok(),refund_inventory:ok()},
            fee_id:"fee".into(),tracks:vec![track],handoffs:vec![],track_inventory:ok(),
            target:f(r::Target{decision_event_id:"decision".into(),cumulative_refund_fen:target,current_effect:ok(),cumulative_same_basis:ok()})},
        context:Some(c::Context{revision:1,binding:ok(),input:ctx})}
}
fn input(n:usize)->c::Input{c::Input{mode:Mode::Synthetic,frame:c::Frame{start:d(1),end:d(7),as_of:d(15)},frame_review:ok(),rows:(0..n).map(row).collect()}}
fn investigation(x:&c::Row)->inv::Input{
    use inv::QuestionKind::*;
    inv::Input{graph:x.remedy.graph.clone(),grant_case_id:x.remedy.graph.case_id.clone(),grant_revision:x.remedy.graph.revision,graph_use:Check::Confirmed,
        fee_id:"fee".into(),contract_id:"contract".into(),grants:[EventIdentity,EventDate,EventParties,ActualTransfer,RefundAllocation,FeeInventory,RefundInventory,
            OverRefund,DirectRelationship,FocusRelationship,FocusBalance,RecruitmentAuthorization,ServiceDelivered,ComparableTerms].into_iter()
            .map(|kind|inv::Grant{kind,permission:Check::Confirmed,necessary:Check::Confirmed,minimized:Check::Confirmed,minutes:10}).collect()}
}
fn approval(v:u64)->rep::Review{rep::Review{version:v,verdict:rep::Verdict::Approved,reviewed_on:d(15),valid_through:d(20),evidence_ref:"fixture-review".into(),
    human:Check::Confirmed,qualified:Check::Confirmed,independent:Check::Confirmed,scope_checked:Check::Confirmed,contrary_evidence_checked:Check::Confirmed,limitations_checked:Check::Confirmed}}
fn release(v:u64)->rep::Release{rep::Release{version:v,released_on:d(15),rights:Check::Confirmed,source_current:Check::Confirmed,response_opportunity_assessed:Check::Confirmed,correction_route_checked:Check::Confirmed,release_ref:"fixture-release".into()}}
fn approve(s:&mut rep::Session,a:&rep::Authorities){
    let v=s.version();
    s.review(&a.methods,rep::ReviewRole::Methods,approval(v),d(15)).unwrap();
    s.review(&a.legal,rep::ReviewRole::Legal,approval(v),d(15)).unwrap();
    s.review(&a.privacy,rep::ReviewRole::Privacy,approval(v),d(15)).unwrap();
    s.approve_internal(&a.release,release(v),d(15)).unwrap();
}
fn aggregate(i:&c::Input)->c::Aggregate{match c::summarize(i).unwrap(){c::Output::Available(a)=>a,_=>panic!("held")}}
#[test]fn all_six_layers_agree_with_independent_oracle(){
    let i=input(30);
    let(mut paid,mut target_total)=(0i64,0i64);
    for (j,x) in i.rows.iter().enumerate(){
        let t=1_000_000+(j%3) as i64*100_000;let p=if j%2==0{t}else{t/5};
        let a=e::audit(&x.context.as_ref().unwrap().input).unwrap();
        let b=g::audit(&x.remedy.graph).unwrap();
        let q=inv::plan(&investigation(x)).unwrap();
        let rr=r::audit(&x.remedy).unwrap();
        assert_eq!(a.observed_unreturned_fee_fen,Some(2_000_000-p));
        assert_eq!(b.observed_balance_fen,a.observed_unreturned_fee_fen);
        assert_eq!(rr.observed_unreturned_fen,b.observed_balance_fen);
        assert_eq!(rr.target_remaining_fen,Some(t-p));
        assert_eq!(rr.elapsed_calendar_days_as_of,Some(9));
        assert_eq!(rr.progress,if j%2==0{r::Progress::Met}else{r::Progress::Partial});
        assert_eq!(q.revision,x.remedy.graph.revision);assert!(!q.fact_promotion_authorized);
        assert!(!q.relationship_evidence.is_empty());assert!(!q.balance_evidence.is_empty());
        assert!(a.legal_entitlement_fen.is_none()&&b.legal_entitlement_fen.is_none()&&rr.legal_entitlement_fen.is_none()&&q.legal_entitlement_fen.is_none());
        paid+=p;target_total+=t;
    }
    assert_eq!((paid,target_total),(19_800_000,33_000_000));
    let a=aggregate(&i);
    assert!(matches!(a.target_met,c::Output::Available(c::Rate{yes:15,no:15,unknown:0,..})));
    assert!(matches!(a.closed_route_and_target_unmet,c::Output::Available(c::Rate{yes:15,no:15,..})));
    let expected=c::Output::Available(c::AmountRate{known:30,unknown:0,matched_fen:paid,target_fen:target_total});
    assert_eq!(a.amount_fulfillment,expected);
    let(mut s,roles)=rep::Session::new(i,d(15)).unwrap();s.draft(&roles.author,d(15)).unwrap();approve(&mut s,&roles);
    let report=s.internal_report(&roles.release,1,d(15),Check::Confirmed).unwrap();
    assert_eq!(report.amount,expected);assert!(!report.public_release_authorized);
    let zh=report.render_zh();assert!(zh.contains("19800000/33000000"));assert!(!zh.contains("participant-"));
}
#[test]fn unverified_refund_stays_unknown_through_report(){
    let mut i=input(30);
    for x in &mut i.rows[..10]{x.remedy.graph.events.last_mut().unwrap().actual_cash_fen=e::Fact::Reported(200_000);}
    let q=inv::plan(&investigation(&i.rows[0])).unwrap();
    assert!(q.questions.iter().any(|v|v.kind==inv::QuestionKind::ActualTransfer&&v.purpose==inv::Purpose::RequiredGap));
    assert!(q.balance_evidence.is_empty());assert_eq!(r::audit(&i.rows[0].remedy).unwrap().progress,r::Progress::Unknown);
    let a=aggregate(&i);assert!(matches!(a.target_met,c::Output::Available(c::Rate{yes:10,no:10,unknown:10,..})));
    let(mut s,roles)=rep::Session::new(i,d(15)).unwrap();s.draft(&roles.author,d(15)).unwrap();
    assert!(s.preview(&roles.author).unwrap().render_zh().contains("确认存在10、确认不存在10、未知10"));
}
#[test]fn duplicate_cash_blocks_report(){let mut i=input(30);i.rows[1].remedy.graph.events.last_mut().unwrap().identity=i.rows[0].remedy.graph.events.last().unwrap().identity.clone();
    let(mut s,a)=rep::Session::new(i,d(15)).unwrap();assert_eq!(s.draft(&a.author,d(15)),Err(rep::Error::Cohort(c::Error::DuplicateCashEvent)));}
#[test]fn no_direct_link_does_not_mean_unrelated(){let mut x=row(0);x.remedy.graph.links.retain(|l|l.from_event!="contract");let p=inv::plan(&investigation(&x)).unwrap();assert!(p.relationship_evidence.is_empty());assert!(p.hypothesis_plan.findings.iter().any(|v|v.hypothesis_id=="unrelated_to_named_contract"&&v.fit==lre_human::investigation::Fit::NotExcluded));}
#[test]fn stale_investigation_grant(){let mut i=investigation(&row(0));i.graph.revision=2;assert_eq!(inv::plan(&i),Err(inv::Error::StaleGrant));}
#[test]fn unlinked_decision_no_target(){let mut x=row(0);x.remedy.graph.links.retain(|l|l.from_event!="decision");assert_eq!(r::audit(&x.remedy).unwrap().progress,r::Progress::Unknown);}
#[test]fn contradictory_context_blocks_report(){let mut i=input(30);i.rows[0].context.as_mut().unwrap().revision=9;
    let(mut s,a)=rep::Session::new(i,d(15)).unwrap();assert_eq!(s.draft(&a.author,d(15)),Err(rep::Error::Cohort(c::Error::ContextMismatch)));}
#[test]fn report_withdrawal_invalidates_prior_approval(){let mut i=input(30);let(mut s,a)=rep::Session::new(i.clone(),d(15)).unwrap();s.draft(&a.author,d(15)).unwrap();approve(&mut s,&a);
    for x in &mut i.rows[..11]{x.withdrawn=true;}s.replace(&a.custodian,i,d(15)).unwrap();assert_eq!(s.draft(&a.author,d(15)),Err(rep::Error::Held(c::Hold::SmallCohort)));assert!(s.internal_report(&a.release,1,d(15),Check::Confirmed).is_err());}
#[test]fn privacy_veto_and_author_cannot_bypass(){let(mut s,a)=rep::Session::new(input(30),d(15)).unwrap();s.draft(&a.author,d(15)).unwrap();let mut v=approval(1);v.verdict=rep::Verdict::Blocked;v.limitations_checked=Check::Unknown;
    s.review(&a.privacy,rep::ReviewRole::Privacy,v,d(15)).unwrap();assert_eq!(s.review(&a.author,rep::ReviewRole::Privacy,approval(1),d(15)),Err(rep::Error::Forbidden));assert_eq!(s.approve_internal(&a.release,release(1),d(15)),Err(rep::Error::NotApproved));}
#[test]fn real_data_mode_rejected_at_all_layers(){let mut x=row(0);x.remedy.graph.mode=Mode::Real;x.context.as_mut().unwrap().input.mode=Mode::Real;
    assert_eq!(e::audit(&x.context.unwrap().input),Err(e::Error::RealDisabled));assert_eq!(g::audit(&x.remedy.graph),Err(g::Error::RealDisabled));assert_eq!(r::audit(&x.remedy),Err(r::Error::RealDisabled));
    let mut q=investigation(&row(0));q.graph.mode=Mode::Real;assert_eq!(inv::plan(&q),Err(inv::Error::RealDisabled));
    let mut i=input(30);i.mode=Mode::Real;assert_eq!(c::summarize(&i),Err(c::Error::RealDisabled));assert!(matches!(rep::Session::new(i,d(15)),Err(rep::Error::RealDisabled)));}
#[test]fn maximum_cohort_functional_boundary(){let i=input(c::MAX_ROWS);assert_eq!(aggregate(&i).participants,c::MAX_ROWS as u32);let mut i=i;i.rows.push(row(c::MAX_ROWS));assert_eq!(c::summarize(&i),Err(c::Error::Limit));}
