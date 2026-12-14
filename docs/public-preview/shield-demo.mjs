const el=id=>document.getElementById(id);
el("scenario").addEventListener("change",()=>{el("result").textContent="情景已变更，请重新生成。";});
try{
  const wasm=await import("./pkg/lre_wasm.js");
  await wasm.default();
  el("engine").textContent="本地 Rust 模块已加载。";
  el("calculate").disabled=false;
  el("calculate").addEventListener("click",()=>{
    try{
      const req={schema_version:"1",mode:"synthetic_fixture",scenario:el("scenario").value};
      const res=JSON.parse(wasm.demo_shield_chinese_json(JSON.stringify(req)));
      el("result").textContent=res.ok&&res.report.synthetic_only===true?res.report.text:"暂无法生成虚构报告。";
    }catch{el("result").textContent="暂无法生成虚构报告。";}
  });
}catch{el("engine").textContent="模块未能加载，请返回基础信息页。";}
