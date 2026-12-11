// Research demo: integer-fen arithmetic only, not Rust/WASM or legal assessment.
const MAX_FEN=1000000000000;
export function parseYuan(raw){
  const s=String(raw).trim();
  if(!s)return null;
  if(!/^\d{1,11}(\.\d{1,2})?$/.test(s))throw new Error("invalid_amount");
  const [whole,fraction=""]=s.split(".");
  const fen=Number(whole)*100+Number(fraction.padEnd(2,"0"));
  if(!Number.isSafeInteger(fen)||fen>MAX_FEN)throw new Error("invalid_amount");
  return fen;
}
export function difference(due,paid,sameBasis){
  const d=parseYuan(due),p=parseYuan(paid);
  return sameBasis===true&&d!==null&&p!==null?d-p:null;
}
export function displayFen(fen){
  const n=Math.abs(fen);
  return (fen<0?"−":"")+Math.floor(n/100)+"."+String(n%100).padStart(2,"0")+" 元";
}
if(typeof document!=="undefined" && document.getElementById("calc")){
  const byId=id=>document.getElementById(id);
  const clear=()=>{byId("result").textContent="输入已改变，请重新计算。";};
  for(const id of ["due","paid","basis"])byId(id).addEventListener("input",clear);
  byId("calculate").addEventListener("click",()=>{
    try{
      const n=difference(byId("due").value,byId("paid").value,byId("basis").checked);
      byId("result").textContent=n===null?"无法确定：请补充金额并确认相同口径。":
        "陈述金额算术差额："+displayFen(n)+"\n未核验，不代表依法可追偿金额。";
    }catch{byId("result").textContent="请输入非负金额，最多两位小数，金额须在演示范围内。";}
  });
}
