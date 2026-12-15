import {start,screen,choose,back,demoHref} from "./expose-dialogue.mjs";
const el=id=>document.getElementById(id);
let current=start();
function render(moveFocus=false){
  const v=screen(current);
  el("options").replaceChildren();el("steps").replaceChildren();el("demo").hidden=true;el("demo").removeAttribute("href");
  el("question").textContent=v.heading;el("result").hidden=v.kind!=="result";
  el("back").disabled=!v.canBack;el("reset").disabled=!v.canBack;
  if(v.kind==="question"){
    const rendered=current;
    for(const o of v.options){const b=document.createElement("button");b.type="button";b.textContent=o.label;b.addEventListener("click",()=>{if(current!==rendered)return;current=choose(current,o.id);render(true);});el("options").append(b);}
    el("status").textContent="虚构对话 · 请选择一句话。";
  }else{
    for(const step of v.steps){const li=document.createElement("li");li.textContent=step;el("steps").append(li);}
    const href=demoHref(v);if(href){el("demo").href=href;el("demo").textContent=v.other==="wage"?"查看工资问题的基础材料清单":"查看这一虚构案例的本地计算";el("demo").hidden=false;}
    el("status").textContent=v.urgent?"请优先核查适用期限。":"虚构对话 · 下一步核查方向。";
  }
  if(moveFocus)el("question").focus();
}
el("back").addEventListener("click",()=>{current=back(current);render(true);});
el("reset").addEventListener("click",()=>{current=start();render(true);});
render();
