const states=Object.freeze({
  partial:{progress:"partial",next:"follow_up_unmet_target",label:"第1步 · 已收到部分退款",action:"保留处理文书和到账记录，请专业人员核对剩余9,000元目标差额的后续路径。",button:"看看对方说已经退了怎么办"},
  unverified:{progress:"unknown",next:"verify_cash",label:"第2步 · 对方称已退，到账待核实",action:"核对第二笔9,000元的银行或支付记录，确认是否实际到账。",button:"看看核实到账后的结果"},
  met:{progress:"met",next:"target_met",label:"第3步 · 本次退款目标已达到",action:"保留到账凭证；本例原收费为20,000元，目标12,000元已到账，但仍有8,000元未对应退款。是否可主张需另行核查。",button:null}
});
export const stages=Object.freeze(Object.keys(states));
export function requestFor(scenario){
  if(!Object.hasOwn(states,scenario))throw new Error("invalid scenario");
  return {schema_version:"1",mode:"synthetic_fixture",scenario};
}
function amount(n){
  if(n===null)return "待核实";
  if(!Number.isSafeInteger(n)||n<0||n>1e12)throw new Error("invalid amount");
  const whole=Math.floor(n/100).toLocaleString("zh-CN");
  return whole+(n%100?"."+String(n%100).padStart(2,"0"):"")+" 元";
}
export function viewFor(result,scenario){
  const r=result?.report;
  if(!Object.hasOwn(states,scenario)||result?.ok!==true||!r||r.scenario!==scenario||
     r.synthetic_only!==true||r.real_service_authorized!==false||r.legal_entitlement_fen!==null||r.closed_route!==true)throw new Error("invalid report");
  const state=states[scenario];
  if(r.progress!==state.progress||r.next!==state.next)throw new Error("wrong stage");
  // Check coherence, never derive replacement money or turn null into zero.
  const {fee_fen:f,matched_receipts_fen:a,target_fen:t,remaining_target_fen:b,observed_unreturned_fen:u}=r;
  const formatted=[f,a,t,b,u].map(amount);
  if(f===null||a===null||t===null||t<=0||t>f||a>t)throw new Error("invalid known amount");
  if(scenario==="unverified"?(b!==null||u!==null):(b!==t-a||u!==f-a))throw new Error("invalid balance");
  if(scenario==="partial"&&(a<=0||b<=0)||scenario==="met"&&b!==0)throw new Error("invalid progress");
  return {label:state.label,fee:formatted[0],received:formatted[1],target:formatted[2],remaining:formatted[3],unreturned:formatted[4],
    targetNote:"本例目标来自已核对的处理记录，不是系统估算的法定应得金额。",
    note:scenario==="unverified"?"第二笔9,000元待核实；待核实不是0元，也不能当作已经到账。":scenario==="met"?"本例原收费20,000元；退款目标12,000元已到账，仍有8,000元未对应退款。是否可主张须另行核查。":"本例已核实到账3,000元，仍差9,000元才达到本次退款目标。",
    closure:scenario==="met"?"本例退款目标已覆盖；不代表原收费全部退回或所有权益都已解决。":"本例有办结记录；办结不代表退款目标已全部到账。",
    action:state.action,button:state.button};
}
