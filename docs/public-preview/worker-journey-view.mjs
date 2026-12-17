const states=Object.freeze({
  partial:{progress:"partial",next:"follow_up_unmet_target",label:"第1步 · 已收到部分退款",action:"保留处理文书和到账记录，请专业人员核对剩余退款的后续路径。",button:"看看对方说已经退了怎么办"},
  unverified:{progress:"unknown",next:"verify_cash",label:"第2步 · 对方称已退，到账待核实",action:"核对第二笔退款的银行或支付记录，确认钱是否确实到了本人账户。",button:"看看核实到账后的结果"},
  met:{progress:"met",next:"target_met",label:"第3步 · 本次退款目标已达到",action:"保留到账记录。若还有其他权益问题，请另行核对；本次目标达到不代表所有损失已弥补。",button:null}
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
    note:scenario==="unverified"?"还有一笔待核实；已到账小计不代表全部到账。":"仅指本例已核实并匹配的退款。",
    closure:scenario==="met"?"本次目标已覆盖；不代表全部权益已解决。":"程序已结案，但结案不等于钱已到账。",
    action:state.action,button:state.button};
}
