//! EXPOSE-006E: fixed fictional utterances, reported-only extraction and scoped review preview.
//! No arbitrary narrative, model call, identity proof, network, or promotion to reviewed facts.
use crate::Check;
use lre_core::cohort::Mode;
use std::{collections::{BTreeMap,BTreeSet},rc::Rc};

#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Fixture{Mixed,RequestedNotPaid,RefundPromised,ConflictingFee,AmbiguousPay,Unknown,Document,ExplicitZero}
impl Fixture{
    pub fn narrative(self)->&'static str{match self{
        Self::Mixed=>"找工作交了两万块钱，说好一个月八千元，进去之后每月只拿到四千元，已经离职，对方不肯退钱。",
        Self::RequestedNotPaid=>"对方让我交两万元，还没有付款。",
        Self::RefundPromised=>"对方答应退三千元，实际到账多少不知道。",
        Self::ConflictingFee=>"我交了两万元，我交了一万元。",
        Self::AmbiguousPay=>"说好八千，后来四千，具体怎么算我不知道。",
        Self::Unknown=>"我说不清发生了什么。",
        Self::Document=>"我已经收到正式处理文书，不知道期限。",
        Self::ExplicitZero=>"我已经核对过记录，实际收到退款零元。",
    }}
}
#[derive(Debug,Clone,Copy,PartialEq,Eq,PartialOrd,Ord)]
pub enum Field{FeeRequested,FeePaid,PromisedMonthlyPay,ReportedMonthlyReceived,RefundPromised,RefundReceived,LeftWork,RefundDispute,DocumentReceived,PayBasis}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Value{AmountFen(u64),Flag(bool),Unknown}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Status{Proposed,Disputed,UserReported,UserUnknown}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Item{
    pub field:Field,pub value:Value,pub status:Status,
    /// Exact source clauses of the fictional fixture, never sent in a review packet.
    pub source_clauses:Vec<&'static str>,
}
#[derive(Debug,Clone,Copy,PartialEq,Eq,PartialOrd,Ord)]
pub enum Topic{RecruitmentFee,Pay,Refund,EmploymentStatus,Document}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Purpose{PaymentReview,PayReview,ProcedureReview}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
enum Role{User,Extractor,Reviewer}
pub struct Access{identity:Rc<()>,role:Role}
pub struct Authorities{pub user:Access,pub extractor:Access,pub reviewer:Access}
#[derive(Debug,Clone,PartialEq,Eq)]
pub enum Error{RealDisabled,Foreign,Forbidden,NotAuthorized,WrongState,InvalidField,InvalidValue,NotConfirmed,EmptySelection,DuplicateField,WrongPurpose,Stale,Overflow}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct PacketItem{pub field:Field,pub value:Value,pub status:Status}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Packet{
    pub revision:u64,pub purpose:Purpose,pub items:Vec<PacketItem>,
    pub synthetic_only:bool,pub fact_promotion_authorized:bool,pub legal_entitlement_fen:Option<i64>,
}
pub struct Ticket{identity:Rc<()>,revision:u64,purpose:Purpose,fields:BTreeSet<Field>}
pub struct Session{
    identity:Rc<()>,fixture:Fixture,revision:u64,consent:bool,stopped:bool,
    items:Option<BTreeMap<Field,Item>>,
    grant:Option<(Purpose,BTreeSet<Field>)>,
}
fn clause(s:&str)->Option<(Field,Value)>{
    use Field::*;use Value::*;
    // Deliberately limited to reviewed fixture strings. No generic NLP accuracy claim.
    Some(match s{
        "找工作交了两万块钱"|"我交了两万元"=>(FeePaid,AmountFen(2_000_000)),
        "我交了一万元"=>(FeePaid,AmountFen(1_000_000)),
        "对方让我交两万元"=>(FeeRequested,AmountFen(2_000_000)),
        "还没有付款"=>(FeePaid,AmountFen(0)),
        "说好一个月八千元"=>(PromisedMonthlyPay,AmountFen(800_000)),
        "进去之后每月只拿到四千元"=>(ReportedMonthlyReceived,AmountFen(400_000)),
        "已经离职"=>(LeftWork,Flag(true)),
        "对方不肯退钱"=>(RefundDispute,Flag(true)),
        "对方答应退三千元"=>(RefundPromised,AmountFen(300_000)),
        "实际到账多少不知道"=>(RefundReceived,Unknown),
        "具体怎么算我不知道"=>(PayBasis,Unknown),
        "我已经收到正式处理文书"=>(DocumentReceived,Flag(true)),
        "实际收到退款零元"=>(RefundReceived,AmountFen(0)),
        _=>return None,
    })
}
fn extract(f:Fixture)->BTreeMap<Field,Item>{
    let mut map:BTreeMap<Field,Item>=BTreeMap::new();
    for s in f.narrative().split(['，','。']).filter(|s|!s.is_empty()){
        if let Some((field,value))=clause(s){
            match map.get_mut(&field){
                Some(item)=>{
                    if !item.source_clauses.contains(&s){item.source_clauses.push(s);}
                    if item.value!=value||item.status==Status::Disputed{item.value=Value::Unknown;item.status=Status::Disputed;}
                }
                None=>{map.insert(field,Item{field,value,status:Status::Proposed,source_clauses:vec![s]});}
            }
        }
    }
    map
}
fn valid(field:Field,value:Value)->bool{
    match value{
        Value::Unknown=>true,
        Value::AmountFen(n)=>n<=1_000_000_000_000&&matches!(field,Field::FeeRequested|Field::FeePaid|Field::PromisedMonthlyPay|Field::ReportedMonthlyReceived|Field::RefundPromised|Field::RefundReceived),
        Value::Flag(_)=>matches!(field,Field::LeftWork|Field::RefundDispute|Field::DocumentReceived),
    }
}
fn permitted(p:Purpose,f:Field)->bool{
    use Field::*;
    match p{
        Purpose::PaymentReview=>matches!(f,FeeRequested|FeePaid|RefundPromised|RefundReceived|RefundDispute),
        Purpose::PayReview=>matches!(f,PromisedMonthlyPay|ReportedMonthlyReceived|PayBasis|LeftWork),
        Purpose::ProcedureReview=>matches!(f,DocumentReceived|LeftWork),
    }
}
impl Session{
    pub fn new(mode:Mode,fixture:Fixture)->Result<(Self,Authorities),Error>{
        if mode!=Mode::Synthetic{return Err(Error::RealDisabled);}
        let identity=Rc::new(());let handle=|role|Access{identity:identity.clone(),role};
        let a=Authorities{user:handle(Role::User),extractor:handle(Role::Extractor),reviewer:handle(Role::Reviewer)};
        Ok((Self{identity,fixture,revision:1,consent:false,stopped:false,items:None,grant:None},a))
    }
    fn auth(&self,a:&Access,role:Role)->Result<(),Error>{
        if !Rc::ptr_eq(&a.identity,&self.identity){return Err(Error::Foreign);}
        if a.role!=role{return Err(Error::Forbidden);}
        if self.stopped{return Err(Error::WrongState);}
        Ok(())
    }
    fn bump(&mut self)->Result<(),Error>{
        self.revision=self.revision.checked_add(1).ok_or(Error::Overflow)?;
        self.grant=None;Ok(())
    }
    pub fn authorize_local(&mut self,a:&Access,check:Check)->Result<(),Error>{
        self.auth(a,Role::User)?;
        self.bump()?;self.consent=check==Check::Confirmed;
        if !self.consent{self.items=None;}Ok(())
    }
    pub fn extract(&mut self,a:&Access)->Result<(),Error>{
        self.auth(a,Role::Extractor)?;
        if !self.consent{return Err(Error::NotAuthorized);}
        if self.items.is_some(){return Err(Error::WrongState);}
        self.bump()?;self.items=Some(extract(self.fixture));Ok(())
    }
    pub fn view(&self,a:&Access)->Result<Vec<Item>,Error>{
        self.auth(a,Role::User)?;
        if !self.consent{return Err(Error::NotAuthorized);}
        Ok(self.items.as_ref().ok_or(Error::WrongState)?.values().cloned().collect())
    }
    /// User acknowledgment means "this is my statement", never independent verification.
    pub fn confirm(&mut self,a:&Access,field:Field)->Result<(),Error>{
        self.auth(a,Role::User)?;
        if !self.consent{return Err(Error::NotAuthorized);}
        let item=self.items.as_ref().ok_or(Error::WrongState)?.get(&field).ok_or(Error::InvalidField)?;
        if item.status!=Status::Proposed{return Err(Error::WrongState);}
        let status=if item.value==Value::Unknown{Status::UserUnknown}else{Status::UserReported};
        self.bump()?;self.items.as_mut().unwrap().get_mut(&field).unwrap().status=status;Ok(())
    }
    /// Synthetic correction of an existing field only. Clears the source association;
    /// the original text is not asserted to support the corrected value.
    pub fn correct(&mut self,a:&Access,field:Field,value:Value)->Result<(),Error>{
        self.auth(a,Role::User)?;
        if !self.consent{return Err(Error::NotAuthorized);}
        if !valid(field,value){return Err(Error::InvalidValue);}
        if !self.items.as_ref().ok_or(Error::WrongState)?.contains_key(&field){return Err(Error::InvalidField);}
        self.bump()?;
        self.items.as_mut().unwrap().insert(field,Item{field,value,status:if value==Value::Unknown{Status::UserUnknown}else{Status::UserReported},source_clauses:vec![]});Ok(())
    }
    pub fn topics(&self,a:&Access)->Result<Vec<Topic>,Error>{
        use Field::*;let items=self.view(a)?;let mut t=BTreeSet::new();
        for item in items{t.insert(match item.field{
            FeeRequested|FeePaid=>Topic::RecruitmentFee,
            PromisedMonthlyPay|ReportedMonthlyReceived|PayBasis=>Topic::Pay,
            RefundPromised|RefundReceived|RefundDispute=>Topic::Refund,
            LeftWork=>Topic::EmploymentStatus,DocumentReceived=>Topic::Document,
        });}
        Ok(t.into_iter().collect())
    }
    /// A separate, explicit grant covers only confirmed reported fields and one purpose.
    /// No raw text, source clauses or unrelated data is exported.
    pub fn grant(&mut self,a:&Access,purpose:Purpose,fields:&[Field])->Result<Ticket,Error>{
        self.auth(a,Role::User)?;
        if !self.consent{return Err(Error::NotAuthorized);}
        if fields.is_empty(){return Err(Error::EmptySelection);}
        let items=self.items.as_ref().ok_or(Error::WrongState)?;
        let mut set=BTreeSet::new();
        for &field in fields{
            if !set.insert(field){return Err(Error::DuplicateField);}
            if !permitted(purpose,field){return Err(Error::WrongPurpose);}
            let item=items.get(&field).ok_or(Error::InvalidField)?;
            if !matches!(item.status,Status::UserReported|Status::UserUnknown){return Err(Error::NotConfirmed);}
        }
        self.bump()?;self.grant=Some((purpose,set.clone()));
        Ok(Ticket{identity:self.identity.clone(),revision:self.revision,purpose,fields:set})
    }
    pub fn packet(&self,a:&Access,t:&Ticket)->Result<Packet,Error>{
        self.auth(a,Role::Reviewer)?;
        if !Rc::ptr_eq(&t.identity,&self.identity){return Err(Error::Foreign);}
        if t.revision!=self.revision{return Err(Error::Stale);}
        if !self.consent||self.grant.as_ref()!=Some(&(t.purpose,t.fields.clone())){return Err(Error::NotAuthorized);}
        let items=self.items.as_ref().ok_or(Error::WrongState)?;
        let rows=t.fields.iter().map(|field|{
            let item=items.get(field).ok_or(Error::InvalidField)?;
            Ok(PacketItem{field:*field,value:item.value,status:item.status})
        }).collect::<Result<Vec<_>,Error>>()?;
        Ok(Packet{revision:self.revision,purpose:t.purpose,items:rows,synthetic_only:true,fact_promotion_authorized:false,legal_entitlement_fen:None})
    }
    pub fn revoke_sharing(&mut self,a:&Access)->Result<(),Error>{self.auth(a,Role::User)?;self.bump()}
    pub fn stop(&mut self,a:&Access)->Result<(),Error>{
        self.auth(a,Role::User)?;self.bump()?;self.stopped=true;self.consent=false;self.items=None;Ok(())
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    fn ready(f:Fixture)->(Session,Authorities){let(mut s,a)=Session::new(Mode::Synthetic,f).unwrap();s.authorize_local(&a.user,Check::Confirmed).unwrap();s.extract(&a.extractor).unwrap();(s,a)}
    fn item(s:&Session,a:&Authorities,f:Field)->Item{s.view(&a.user).unwrap().into_iter().find(|x|x.field==f).unwrap()}
    #[test]fn mixed_keeps_multiple_topics_and_no_contract_inference(){let(s,a)=ready(Fixture::Mixed);assert_eq!(s.topics(&a.user).unwrap(),vec![Topic::RecruitmentFee,Topic::Pay,Topic::Refund,Topic::EmploymentStatus]);assert_eq!(item(&s,&a,Field::FeePaid).value,Value::AmountFen(2_000_000));assert_eq!(item(&s,&a,Field::PromisedMonthlyPay).value,Value::AmountFen(800_000));assert_eq!(item(&s,&a,Field::ReportedMonthlyReceived).value,Value::AmountFen(400_000));assert!(!s.view(&a.user).unwrap().iter().any(|i|i.field==Field::RefundReceived));}
    #[test]fn source_clauses_are_exact(){let(s,a)=ready(Fixture::Mixed);for x in s.view(&a.user).unwrap(){assert!(x.source_clauses.iter().all(|v|Fixture::Mixed.narrative().contains(v)));assert_eq!(x.status,Status::Proposed);}}
    #[test]fn fee_request_not_payment(){let(s,a)=ready(Fixture::RequestedNotPaid);assert_eq!(item(&s,&a,Field::FeeRequested).value,Value::AmountFen(2_000_000));assert_eq!(item(&s,&a,Field::FeePaid).value,Value::AmountFen(0));}
    #[test]fn promised_refund_not_receipt(){let(s,a)=ready(Fixture::RefundPromised);assert_eq!(item(&s,&a,Field::RefundPromised).value,Value::AmountFen(300_000));assert_eq!(item(&s,&a,Field::RefundReceived).value,Value::Unknown);}
    #[test]fn conflict_requires_correction(){let(mut s,a)=ready(Fixture::ConflictingFee);assert_eq!(item(&s,&a,Field::FeePaid).status,Status::Disputed);assert_eq!(s.confirm(&a.user,Field::FeePaid),Err(Error::WrongState));s.correct(&a.user,Field::FeePaid,Value::AmountFen(1_000_000)).unwrap();let i=item(&s,&a,Field::FeePaid);assert_eq!(i.status,Status::UserReported);assert!(i.source_clauses.is_empty());}
    #[test]fn ambiguous_salary_not_assumed_monthly(){let(s,a)=ready(Fixture::AmbiguousPay);assert_eq!(s.view(&a.user).unwrap().len(),1);assert_eq!(item(&s,&a,Field::PayBasis).value,Value::Unknown);}
    #[test]fn explicit_zero_distinct_from_unknown(){let(s,a)=ready(Fixture::ExplicitZero);assert_eq!(item(&s,&a,Field::RefundReceived).value,Value::AmountFen(0));}
    #[test]fn unknown_narrative_no_invented_fields(){let(s,a)=ready(Fixture::Unknown);assert!(s.view(&a.user).unwrap().is_empty());}
    #[test]fn document_is_separate_topic(){let(s,a)=ready(Fixture::Document);assert_eq!(s.topics(&a.user).unwrap(),vec![Topic::Document]);}
    #[test]fn extraction_requires_consent(){let(mut s,a)=Session::new(Mode::Synthetic,Fixture::Mixed).unwrap();assert_eq!(s.extract(&a.extractor),Err(Error::NotAuthorized));s.authorize_local(&a.user,Check::Refuted).unwrap();assert_eq!(s.extract(&a.extractor),Err(Error::NotAuthorized));}
    #[test]fn extractor_cannot_confirm_or_grant(){let(mut s,a)=ready(Fixture::Mixed);assert_eq!(s.confirm(&a.extractor,Field::FeePaid),Err(Error::Forbidden));assert!(matches!(s.grant(&a.extractor,Purpose::PaymentReview,&[Field::FeePaid]),Err(Error::Forbidden)));}
    #[test]fn proposed_cannot_share(){let(mut s,a)=ready(Fixture::Mixed);assert!(matches!(s.grant(&a.user,Purpose::PaymentReview,&[Field::FeePaid]),Err(Error::NotConfirmed)));}
    #[test]fn only_minimal_reported_packet(){let(mut s,a)=ready(Fixture::Mixed);s.confirm(&a.user,Field::FeePaid).unwrap();let t=s.grant(&a.user,Purpose::PaymentReview,&[Field::FeePaid]).unwrap();let p=s.packet(&a.reviewer,&t).unwrap();assert_eq!(p.items,vec![PacketItem{field:Field::FeePaid,value:Value::AmountFen(2_000_000),status:Status::UserReported}]);assert!(!p.fact_promotion_authorized&&p.legal_entitlement_fen.is_none());}
    #[test]fn purpose_scope_and_duplicate_rejected(){let(mut s,a)=ready(Fixture::Mixed);s.confirm(&a.user,Field::FeePaid).unwrap();assert!(matches!(s.grant(&a.user,Purpose::PayReview,&[Field::FeePaid]),Err(Error::WrongPurpose)));assert!(matches!(s.grant(&a.user,Purpose::PaymentReview,&[Field::FeePaid,Field::FeePaid]),Err(Error::DuplicateField)));}
    #[test]fn correction_invalidates_ticket(){let(mut s,a)=ready(Fixture::Mixed);s.confirm(&a.user,Field::FeePaid).unwrap();let t=s.grant(&a.user,Purpose::PaymentReview,&[Field::FeePaid]).unwrap();s.correct(&a.user,Field::FeePaid,Value::Unknown).unwrap();assert_eq!(s.packet(&a.reviewer,&t),Err(Error::Stale));let t=s.grant(&a.user,Purpose::PaymentReview,&[Field::FeePaid]).unwrap();assert_eq!(s.packet(&a.reviewer,&t).unwrap().items[0].status,Status::UserUnknown);}
    #[test]fn unknown_confirmation_not_zero(){let(mut s,a)=ready(Fixture::RefundPromised);s.confirm(&a.user,Field::RefundReceived).unwrap();let t=s.grant(&a.user,Purpose::PaymentReview,&[Field::RefundReceived]).unwrap();assert_eq!(s.packet(&a.reviewer,&t).unwrap().items[0].value,Value::Unknown);}
    #[test]fn revoke_sharing_retains_local_view(){let(mut s,a)=ready(Fixture::Mixed);s.confirm(&a.user,Field::FeePaid).unwrap();let t=s.grant(&a.user,Purpose::PaymentReview,&[Field::FeePaid]).unwrap();s.revoke_sharing(&a.user).unwrap();assert_eq!(s.packet(&a.reviewer,&t),Err(Error::Stale));assert!(!s.view(&a.user).unwrap().is_empty());}
    #[test]fn withdraw_local_clears_current_draft(){let(mut s,a)=ready(Fixture::Mixed);s.authorize_local(&a.user,Check::Unknown).unwrap();assert_eq!(s.view(&a.user),Err(Error::NotAuthorized));s.authorize_local(&a.user,Check::Confirmed).unwrap();assert_eq!(s.view(&a.user),Err(Error::WrongState));}
    #[test]fn stop_no_restart(){let(mut s,a)=ready(Fixture::Mixed);s.stop(&a.user).unwrap();assert_eq!(s.authorize_local(&a.user,Check::Confirmed),Err(Error::WrongState));}
    #[test]fn foreign_ticket_and_handle(){let(mut s,a)=ready(Fixture::Mixed);let(other,b)=ready(Fixture::Mixed);s.confirm(&a.user,Field::FeePaid).unwrap();let t=s.grant(&a.user,Purpose::PaymentReview,&[Field::FeePaid]).unwrap();assert_eq!(other.packet(&b.reviewer,&t),Err(Error::Foreign));assert_eq!(s.packet(&b.reviewer,&t),Err(Error::Foreign));}
    #[test]fn invalid_correction_and_real_mode(){let(mut s,a)=ready(Fixture::Mixed);assert_eq!(s.correct(&a.user,Field::FeePaid,Value::Flag(true)),Err(Error::InvalidValue));assert!(matches!(Session::new(Mode::Real,Fixture::Mixed),Err(Error::RealDisabled)));}
}
