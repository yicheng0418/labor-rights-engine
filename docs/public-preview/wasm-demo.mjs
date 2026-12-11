import {parseYuan,displayFen} from "./calculator.mjs";
const el=id=>document.getElementById(id);
const stage=el("stage");
const urgent=()=>{
  el("urgent").textContent=stage.value==="award_received"?"请立即核查裁决送达日期和救济期限，不要等待计算。":
    stage.value==="effective_instrument_unpaid"?"请及时咨询生效文书的执行救济。":"";
};
for(const id of ["due","paid","basis","stage"])el(id).addEventListener("input",()=>{
  urgent();el("result").textContent="输入已改变，请重新计算。";
});
try{
  const wasm=await import("./pkg/lre_wasm.js");
  await wasm.default();
  el("engine").textContent="Rust 模块已加载，计算在本机执行。";
  el("calculate").disabled=false;
  el("calculate").addEventListener("click",()=>{
    urgent();
    try{
      const request={schema_version:"1",jurisdiction:"unknown",currency:"CNY",
        period_start:"2026-11-01",period_end:"2026-11-30",as_of:"2026-12-11",
        stage:stage.value,reported_due_fen:parseYuan(el("due").value),
        reported_paid_fen:parseYuan(el("paid").value),reported_same_basis:el("basis").checked};
      const v=JSON.parse(wasm.assess_reported_json(JSON.stringify(request)));
      if(!v.ok){el("result").textContent="输入不能核算，请核对；紧急救济提示仍有效。";return;}
      const n=v.report.reported_difference_fen;
      el("result").textContent=(n===null?"无法确定差额。":"陈述金额算术差额："+displayFen(n))+
        "\n尚未核验，不代表依法可追偿金额。";
    }catch{el("result").textContent="请核对金额；可以留空表示未知。";}
  });
}catch{
  el("engine").textContent="Rust 模块未能加载。可返回基础页面进行免费算术演示及查阅官方资料。";
}
