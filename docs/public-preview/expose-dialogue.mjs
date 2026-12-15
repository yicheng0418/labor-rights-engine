// EXPOSE-006C: fixed fictional dialogue, not natural-language classification.
// No user text, personal data, model, storage, network or factual attestation.
const options = Object.freeze({
  start: Object.freeze([
    ["fee","找工作时，对方让我先交钱。"],
    ["promise","说好的工资，签合同时变了。"],
    ["refund","对方说退钱，可我没弄明白退了多少。"],
    ["wage","我干了活，工资却没有发全。"],
    ["document","我已经收到处理文书，不知道下一步怎么办。"],
    ["unknown","我说不清，或者有好几个问题。"],
  ]),
  refund: Object.freeze([
    ["unverified","说退了，但还没有可靠的到账记录。"],
    ["partial","有办结记录，只收到部分退款。"],
    ["met","达到约定退款目标，但原收费仍有余额。"],
    ["unsure","我不知道，先告诉我需要核对什么。"],
  ]),
});
const results=Object.freeze({
  fee:{heading:"先弄清这笔钱为什么要交。",steps:["保留原招聘信息和收费约定。","核对实际付款及收款记录。","核对收费对应的服务及招聘授权。"],scenario:"recruitment_fee"},
  promise:{heading:"先把招聘承诺与合同对照起来。",steps:["保留原招聘承诺和合同。","核对是否为同一岗位、工时和工资口径。"],scenario:"pay_promise"},
  unverified:{heading:"先确认钱是不是真的到账。",steps:["核对实际银行或支付记录。","确认退款对应哪笔原收费。"],scenario:"refund_unverified"},
  partial:{heading:"办结和收到钱是两回事。",steps:["核对累计退款目标及实际到账。","保留已有处理文书及送达记录。"],scenario:"partial_refund"},
  met:{heading:"达到退款目标不代表所有损失都已弥补。",steps:["区分原收费和累计退款目标。","保留到账记录，核对目标范围。"],scenario:"target_met"},
  unsure:{heading:"不知道也可以，先不计算金额。",steps:["保留已有收费、退款和沟通记录。","核对到账及原收费归属；不清楚的地方留空。"],scenario:null},
  wage:{heading:"先弄清工资约定、实际到账和扣款。",steps:["保留工资约定、工作记录和支付记录。","如果有扣款，保留对应项目及理由。"],scenario:null,other:"shield"},
  document:{heading:"请优先核查文书和适用期限，不要等待演示。",steps:["保留完整文书和送达日期。","尽快咨询当地主管部门或独立专业人员，确认适用程序及期限。"],scenario:null,urgent:true},
  unknown:{heading:"不必先判断这是什么法律问题。",steps:["保留手头已有的材料，不必为了演示重新寻找或提交资料。","如果已收到正式文书，及时独立核查期限；其他不清楚的问题也可寻求专业帮助。"],scenario:null},
});
const frozenResults=Object.fromEntries(Object.entries(results).map(([k,v])=>[k,Object.freeze({...v,steps:Object.freeze([...v.steps])})]));
function valid(s){
  if(!s||typeof s!=="object"||!Array.isArray(s.path)||s.path.length>2)return false;
  const p=s.path;
  if(p.length===0)return true;
  if(!options.start.some(([k])=>k===p[0]))return false;
  if(p.length===1)return true;
  return p[0]==="refund"&&options.refund.some(([k])=>k===p[1]);
}
function state(path){return Object.freeze({path:Object.freeze([...path])});}
export function start(){return state([]);}
export function screen(s){
  if(!valid(s))throw new Error("invalid state");
  const p=s.path;
  if(p.length===0||p.length===1&&p[0]==="refund"){
    const stage=p.length===0?"start":"refund";
    return {kind:"question",heading:stage==="start"?"你想了解哪一种虚构情况？":"这个虚构例子里，退款是什么情况？",options:options[stage].map(([id,label])=>({id,label})),canBack:p.length>0};
  }
  const key=p.at(-1),r=frozenResults[key];
  return {kind:"result",heading:r.heading,steps:[...r.steps],scenario:r.scenario,other:r.other??null,urgent:r.urgent===true,canBack:true};
}
export function choose(s,id){
  const v=screen(s);
  if(v.kind!=="question"||!v.options.some(o=>o.id===id))throw new Error("invalid choice");
  return state([...s.path,id]);
}
export function back(s){if(!valid(s))throw new Error("invalid state");return state(s.path.slice(0,-1));}
export function demoHref(v){
  if(!v||v.kind!=="result")return null;
  const allowed=["recruitment_fee","pay_promise","refund_unverified","partial_refund","target_met"];
  if(allowed.includes(v.scenario))return "expose-demo.html#"+v.scenario;
  if(v.other==="shield")return "shield-demo.html";
  return null;
}
