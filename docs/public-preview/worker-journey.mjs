import {stages,requestFor,viewFor} from "./worker-journey-view.mjs";
const el=id=>document.getElementById(id);
let engine=null,index=0;
function clear(){
  el("result").hidden=true;
  for(const id of ["stage-label","received","receipt-note","target","remaining","target-note","closure","action","fee","unreturned"])el(id).textContent="";
  el("details").open=false;
  el("next").textContent="";el("next").hidden=true;el("back").disabled=true;
}
function show(i,focus=true){
  clear();
  el("restart").hidden=true;
  try{
    const s=stages[i];
    const v=viewFor(JSON.parse(engine.demo_worker_journey_json(JSON.stringify(requestFor(s)))),s);
    index=i;
    for(const [id,key] of Object.entries({"stage-label":"label",received:"received","receipt-note":"note",target:"target",remaining:"remaining","target-note":"targetNote",closure:"closure",action:"action",fee:"fee",unreturned:"unreturned"}))el(id).textContent=v[key];
    el("next").hidden=v.button===null;
    el("next").textContent=v.button??"";
    el("back").disabled=i===0;
    el("status").textContent="虚构案例 · "+v.label;
    el("result").hidden=false;el("reset").disabled=false;
  }catch{
    clear();el("status").textContent="本次计算未完成，没有可显示的结果。";
    el("restart").hidden=false;
  }
  if(focus)el("heading").focus();
}
el("next").addEventListener("click",()=>{if(!el("result").hidden&&index<stages.length-1)show(index+1);});
el("back").addEventListener("click",()=>{if(!el("result").hidden&&index>0)show(index-1);});
el("reset").addEventListener("click",()=>{
  clear();index=0;el("status").textContent="演示已清除。没有保存任何本次演示状态。";
  el("restart").hidden=false;el("reset").disabled=true;el("begin").focus();
});
el("begin").addEventListener("click",()=>{if(engine)show(0);});
let timer;
try{
  engine=await Promise.race([(async()=>{const w=await import("./pkg/lre_wasm.js");await w.default();return w;})(),
    new Promise((_,reject)=>{timer=setTimeout(()=>reject(new Error("timeout")),8000);})]);
  show(0,false);
}catch{
  clear();el("status").textContent="本地计算模块未加载，暂不能显示金额。可以先查看下方材料提示。";
  el("reset").disabled=true;el("restart").hidden=true;
}finally{clearTimeout(timer);}
