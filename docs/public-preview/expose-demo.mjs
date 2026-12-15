import {requestFor,viewFor} from "./expose-view.mjs";
const el=id=>document.getElementById(id);
const choices=[...document.querySelectorAll("button[data-scenario]")];
function clear(){
  el("result").hidden=true;el("facts").replaceChildren();el("other-facts").replaceChildren();el("more").open=false;el("evidence").replaceChildren();el("progress").textContent="";
  choices.forEach(b=>b.setAttribute("aria-pressed","false"));el("status").textContent="请选择一个情景。";
}
el("reset").addEventListener("click",()=>{clear();choices[0].focus();});
try{
  const wasm=await import("./pkg/lre_wasm.js");await wasm.default();
  el("engine").textContent="本地 Rust 模块已加载。";el("reset").disabled=false;
  for(const b of choices){
    b.disabled=false;b.addEventListener("click",()=>{
      clear();
      try{
        const request=requestFor(b.dataset.scenario);
        const view=viewFor(JSON.parse(wasm.demo_expose_json(JSON.stringify(request))),request.scenario);
        for(const [id,items] of [["facts",view.primary],["other-facts",view.other]])for(const [name,value] of items){
          const group=document.createElement("div"),dt=document.createElement("dt"),dd=document.createElement("dd");
          dt.textContent=name;dd.textContent=value;group.append(dt,dd);el(id).append(group);
        }
        for(const item of view.evidence){const li=document.createElement("li");li.textContent=item;el("evidence").append(li);}
        el("progress").textContent=view.progress;b.setAttribute("aria-pressed","true");
        el("result").hidden=false;el("status").textContent="虚构案例已核查。";
      }catch{clear();el("status").textContent="暂无法核查此虚构情景，请重试。";}
    });
  }
  // Only fixed fictional scenario IDs from the guide; never interpret free text or URL queries.
  const requested=location.hash.slice(1);
  const selected=choices.find(b=>b.dataset.scenario===requested);
  if(selected)selected.click();
}catch{el("engine").textContent="本地模块未加载，暂不能计算；仍可查看基础信息。";}
