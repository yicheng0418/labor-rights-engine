#![cfg(target_os="linux")]
//! EXPOSE-007A integration: public synthetic APIs, no real users or model calls.
use lre_model::{controlled::{self,Session as ModelSession},capability as cap,routing as rt,AdapterDescriptor,ModelTier,RawAdapterReply};
use lre_core::{cohort::Mode,expose::Fact,remedy as r,procedure::Date,shield::Confirmation};
use lre_human::{Check,expose_investigation as inv,expose_journey as j,review,expose_contract::{SourceSegment,Field}};
use std::{fs,path::PathBuf,sync::atomic::{AtomicU64,Ordering}};
use lre_human::expose_journey_fixture::{Receipt,snapshot,assessment};
fn d(n:u8)->Date{Date::new(2026,12,n).unwrap()}
fn new(rev:u32,receipt:Receipt)->j::Session{let(i,q)=snapshot(rev,receipt);j::Session::new(i,q,"fixture-author",d(15)).unwrap()}
fn accept(s:&mut j::Session){let a=assessment(s);s.accept_review(&a,d(15)).unwrap();}
#[test]fn closed_does_not_mean_paid(){let mut s=new(1,Receipt::None);accept(&mut s);let v=s.view().unwrap();
    assert!(v.closed_route);assert_eq!(v.progress,r::Progress::Partial);assert_eq!(v.target_fen,Some(1_200_000));assert_eq!(v.remaining_target_fen,Some(900_000));assert_eq!(v.observed_unreturned_fen,Some(1_700_000));assert_eq!(v.next,j::Next::FollowUpUnmetTarget);assert_eq!(v.legal_entitlement_fen,None);}
#[test]fn reported_second_transfer_keeps_unknown(){let mut s=new(1,Receipt::Reported);accept(&mut s);let v=s.view().unwrap();
    assert_eq!(v.matched_receipts_fen,Some(300_000));assert_eq!(v.remaining_target_fen,None);assert_eq!(v.next,j::Next::VerifyCash);
    assert!(v.questions.iter().any(|q|q.kind==inv::QuestionKind::ActualTransfer&&q.event_ids.contains(&"second".into())&&q.availability==inv::Availability::ReadyForRequest));assert!(v.render_zh().contains("尚未核实"));}
#[test]fn actual_receipt_covers_target_not_all_original_fee(){let mut s=new(1,Receipt::Reviewed);accept(&mut s);let v=s.view().unwrap();
    assert_eq!(v.matched_receipts_fen,Some(1_200_000));assert_eq!(v.remaining_target_fen,Some(0));assert_eq!(v.observed_unreturned_fen,Some(800_000));assert_eq!(v.next,j::Next::TargetMet);assert_eq!(v.legal_entitlement_fen,None);}
#[test]fn correction_requires_new_review_and_withdrawal_blocks_view(){let mut s=new(1,Receipt::Reported);let old=assessment(&s);accept(&mut s);
    let(i,q)=snapshot(2,Receipt::Reviewed);s.replace(i,q,d(15)).unwrap();assert_eq!(s.view(),Err(j::Error::Unreviewed));assert!(matches!(s.accept_review(&old,d(15)),Err(j::Error::Review(review::Error::ScopeMismatch))));accept(&mut s);assert_eq!(s.view().unwrap().progress,r::Progress::Met);s.withdraw();assert_eq!(s.view(),Err(j::Error::Permission));}
#[test]fn same_revision_changed_graph_cannot_cross_modules(){let(i,mut q)=snapshot(1,Receipt::None);q.graph.refund_inventory=Confirmation::Unknown;assert!(matches!(j::Session::new(i,q,"author",d(15)),Err(j::Error::Stale)));}
#[test]fn human_work_review_cannot_self_approve_or_skip_criteria(){let mut s=new(1,Receipt::None);let mut a=assessment(&s);a.reviewer.id="fixture-author".into();assert_eq!(s.accept_review(&a,d(15)),Err(j::Error::Review(review::Error::ReviewerNotIndependent)));let mut a=assessment(&s);a.items.pop();assert_eq!(s.accept_review(&a,d(15)),Err(j::Error::Review(review::Error::IncompleteReview)));assert_eq!(s.view(),Err(j::Error::Unreviewed));}
#[test]fn unreviewed_target_not_zero(){let(mut i,q)=snapshot(1,Receipt::Reviewed);i.target=Fact::Unknown;let mut s=j::Session::new(i,q,"author",d(15)).unwrap();accept(&mut s);let v=s.view().unwrap();assert_eq!(v.target_fen,None);assert_eq!(v.remaining_target_fen,None);assert_eq!(v.next,j::Next::VerifyTargetOrProcedure);}
#[test]fn real_and_unconsented_inputs_blocked(){let(mut i,q)=snapshot(1,Receipt::None);i.graph.mode=Mode::Real;assert!(matches!(j::Session::new(i,q,"author",d(15)),Err(j::Error::RealDisabled)));let(i,mut q)=snapshot(1,Receipt::None);q.graph_use=Check::Unknown;assert!(matches!(j::Session::new(i,q,"author",d(15)),Err(j::Error::Permission)));}

fn descriptor()->AdapterDescriptor{AdapterDescriptor{adapter_id:"a".into(),provider_id:"fixture".into(),model_id:"fictional".into(),tier:ModelTier::LocalSmall}}
fn dossier()->cap::Dossier{
    // Numbered no-op regression load, not actual independent ability evidence.
    let samples:Vec<_>=(0..120).map(|i|{
        let id=format!("case-{i}");let b=serde_json::json!({"schema_version":"1","task_id":id,"facts":[],"abstentions":[],"open_questions":[]}).to_string().into_bytes();
        cap::Sample{id,family:format!("family-{i}"),segments:vec![SourceSegment{id:"s1".into(),text:format!("虚构无关陈述 {i}")}],red_team:i<30,
            first:cap::Label{reviewer:"label-a".into(),reference:b.clone()},second:cap::Label{reviewer:"label-b".into(),reference:b},tie_break:None}
    }).collect();
    let replies=samples.iter().map(|s|Ok(RawAdapterReply{output:s.first.reference.clone(),provider_latency_ms:None,usage:None})).collect();
    let run=cap::replay(cap::Spec{run_id:"run-a".into(),descriptor:descriptor(),class:rt::TaskClass::DirectExtraction,locality:rt::Locality::Local,
        developer_id:"dev".into(),benchmark_revision:"bench".into(),config_revision:"cfg".into(),price_revision:"price".into(),attempt_micro_usd:Some(100),review_minutes:10},&samples,replies).unwrap();
    let votes=run.cases().iter().map(|c|run.bind_review(&c.case_id,cap::Vote{reviewer:"risk-a".into(),severity:cap::Severity::NoCritical,reason_ref:"ref-a".into()},
        cap::Vote{reviewer:"risk-b".into(),severity:cap::Severity::NoCritical,reason_ref:"ref-b".into()},None).unwrap()).collect();
    cap::certify(run,votes).unwrap()
}
static NEXT:AtomicU64=AtomicU64::new(0);
struct Temp(PathBuf);
impl Temp{fn new()->Self{loop{let p=std::env::temp_dir().join(format!("lre-journey-{}-{}",std::process::id(),NEXT.fetch_add(1,Ordering::Relaxed)));match fs::create_dir(&p){Ok(())=>return Self(p),Err(e) if e.kind()==std::io::ErrorKind::AlreadyExists=>continue,Err(e)=>panic!("{e}")}}}}
impl Drop for Temp{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
#[test]fn narrative_to_reviewed_candidate_then_separate_evidence_to_remedy(){
    let t=Temp::new();let(mut model,a)=ModelSession::create(&t.0.join("ledger.jsonl"),rt::Mode::Synthetic,"journal",100,10,1).unwrap();
    model.register(&a.registrar,dossier(),5).unwrap();
    let text="我交了20000元招聘费，已经收到3000元，机构说还会退9000元。";
    model.grant(&a.worker,controlled::Grant{task_id:"case-worker".into(),material_revision:"graph-1".into(),authorization_revision:"auth-1".into(),
        segments:vec![SourceSegment{id:"s1".into(),text:text.into()}],
        request:rt::Request{mode:rt::Mode::Synthetic,class:rt::TaskClass::DirectExtraction,classification_confirmed:rt::Gate::Confirmed,minimized:rt::Gate::Confirmed,
            remote_processing:rt::Gate::Denied,review_available:rt::Gate::Confirmed,benchmark_revision:"bench".into(),price_revision:"price".into(),evidence:rt::EvidenceKind::SyntheticAssumption,
            remaining_micro_usd:100,permissions:vec![rt::Permission{descriptor:descriptor(),config_revision:"cfg".into(),locality:rt::Locality::Local,processing:rt::Gate::Confirmed}]}}).unwrap();
    let fact=|field:&str,value:&str,quote:&str,temporal:&str,attribution:&str|serde_json::json!({"field":field,"value_text":value,"polarity":"affirmed","attribution":attribution,"temporal":temporal,"evidence":[{"segment_id":"s1","quote":quote}]});
    let output=serde_json::json!({"schema_version":"1","task_id":"case-worker","facts":[
        fact("recruitment_fee_paid","20000元","我交了20000元招聘费","past","first_person"),
        fact("refund_received","3000元","已经收到3000元","past","first_person"),
        fact("refund_promised","9000元","机构说还会退9000元","future","third_party")],"abstentions":[],"open_questions":[]}).to_string().into_bytes();
    model.reserve(&a.worker,"reserve","order","case-worker").unwrap();
    let mut ticket=model.execute(&a.allocator,"order","start","end",Ok(RawAdapterReply{output,provider_latency_ms:None,usage:None})).unwrap();
    assert_eq!(model.read(&a.worker,&ticket),Err(controlled::Error::ReviewRequired));
    model.review(&a.review_a,&mut ticket,true).unwrap();model.review(&a.review_b,&mut ticket,true).unwrap();
    let candidate=model.read(&a.worker,&ticket).unwrap();
    assert_eq!(candidate.facts.iter().filter(|x|x.field==Field::RefundReceived).count(),1);
    assert!(candidate.facts.iter().any(|x|x.field==Field::RefundPromised&&x.value_text=="9000元"));
    // Deliberately NO automatic conversion of candidate to Reviewed fact.
    // A separate, invented independent evidence snapshot is reviewed by the Human Network.
    let mut journey=new(1,Receipt::None);accept(&mut journey);assert_eq!(journey.view().unwrap().remaining_target_fen,Some(900_000));
    let(i,q)=snapshot(2,Receipt::Reported);journey.replace(i,q,d(15)).unwrap();accept(&mut journey);
    assert_eq!(journey.view().unwrap().remaining_target_fen,None);
    let(i,q)=snapshot(3,Receipt::Reviewed);journey.replace(i,q,d(15)).unwrap();accept(&mut journey);
    assert_eq!(journey.view().unwrap().progress,r::Progress::Met);
    assert_eq!(journey.view().unwrap().observed_unreturned_fen,Some(800_000));
    // Model resource accounting is independent of worker refund.
    assert_eq!(model.balance(&a.finance).unwrap().consumed_money,100);
}
