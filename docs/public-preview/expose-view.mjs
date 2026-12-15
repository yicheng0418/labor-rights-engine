const scenarios=new Set(["recruitment_fee","pay_promise","refund_unverified","partial_refund","target_met"]);
export function requestFor(scenario){
  if(!scenarios.has(scenario))throw new Error("invalid scenario");
  return {schema_version:"1",mode:"synthetic_fixture",scenario};
}
function money(n){
  if(n===null)return "待核实（不是零）";
  if(!Number.isSafeInteger(n)||Math.abs(n)>1e12)throw new Error("invalid amount");
  return (n<0?"-":"")+Math.floor(Math.abs(n)/100)+"."+String(Math.abs(n)%100).padStart(2,"0")+"元";
}
const progress=Object.freeze({unknown:"退款目标兑现情况待核实",no_receipt:"完整核查下尚无匹配到账",partial:"部分达到退款目标",met:"达到本次累计退款目标",above_target:"超出目标，需重新核对归属"});
export function viewFor(result,scenario){
  const r=result?.report;
  if(result?.ok!==true||!r||!scenarios.has(scenario)||r.scenario!==scenario||r.synthetic_only!==true||r.legal_determination!==false||r.real_service_authorized!==false||r.verified_claim_fen!==null||
      !Object.hasOwn(progress,r.progress)||typeof r.procedure_closed!=="boolean"||!Array.isArray(r.evidence_to_review)||r.evidence_to_review.length>20||
      r.evidence_to_review.some(x=>typeof x!=="string"||x.length>100))throw new Error("invalid report");
  const facts=[["原始收费",money(r.fee_fen)],["原收费观察未返还额",money(r.observed_unreturned_fen)],
    ["同口径月基薪差额",money(r.monthly_base_difference_fen)],["累计退款目标",money(r.target_fen)],
    ["匹配目标的实际到账",money(r.matched_to_target_fen)],["目标尚未匹配金额",money(r.target_remaining_fen)]];
  const primaryIndices=scenario==="recruitment_fee"?[0,1]:scenario==="pay_promise"?[2,0]:[4,5];
  const headline=scenario==="recruitment_fee"?"先核对收费与合同是否有关，以及收费对应的服务。":scenario==="pay_promise"?"先比较同岗位、同工时的固定月工资，不直接认定欠薪。":(r.procedure_closed?"本例有办结记录；":"本例未提供办结记录；")+progress[r.progress]+"。";
  return {facts,primary:primaryIndices.map(i=>facts[i]),other:facts.filter((_,i)=>!primaryIndices.includes(i)),
    evidence:[...r.evidence_to_review],progress:headline};
}