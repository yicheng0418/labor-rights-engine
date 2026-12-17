import {readFileSync} from "node:fs";
import assert from "node:assert/strict";
import {pathToFileURL} from "node:url";
import {resolve} from "node:path";
const root=resolve("docs/public-preview/pkg");
const {default:init,assess_reported_json,demo_shield_json,demo_shield_chinese_json,demo_expose_json,demo_worker_journey_json}=await import(pathToFileURL(resolve(root,"lre_wasm.mjs")).href);
await init({module_or_path:readFileSync(resolve(root,"lre_wasm_bg.wasm"))});
const sample=JSON.parse(readFileSync("interfaces/examples/reported-wage-request.json","utf8"));
const assess=v=>JSON.parse(assess_reported_json(JSON.stringify(v)));
const r=assess(sample);
assert.equal(r.ok,true);
assert.equal(r.report.reported_difference_fen,300000);
assert.equal(r.report.verified_claim_fen,null);
assert.equal(r.report.legal_determination,false);
const missing=assess({...sample,reported_paid_fen:null,stage:"award_received"});
assert.equal(missing.report.reported_difference_fen,null);
assert.ok(missing.report.actions.includes("review_award_deadline_immediately"));
assert.equal(assess({...sample,verification_status:"verified"}).ok,false);
assert.equal(assess({...sample,reported_same_basis:false}).report.reported_difference_fen,null);
console.log("Compiled WASM integration: synthetic scenarios passed");

const fixture=JSON.parse(readFileSync("interfaces/examples/shield-fixture-request-v1.json","utf8"));
const demo=v=>JSON.parse(demo_shield_json(JSON.stringify(v)));
const shield=demo(fixture);
assert.equal(shield.ok,true);
assert.equal(shield.report.synthetic_only,true);
assert.equal(shield.report.verified_claim_fen,null);
assert.equal(shield.report.hypothetical.effective_hourly_fen_floor,2200);
assert.equal(shield.report.necessary_extension_seconds,100);
assert.equal(shield.report.linked_penalty_lead,true);
assert.equal(demo({...fixture,scenario:"missing_evidence"}).report.task_status,"undetermined");
assert.equal(demo({...fixture,scenario:"partial_refund"}).report.hypothetical.refund_unmatched_fen,3000);
assert.equal(demo({...fixture,mode:"real"}).ok,false);
assert.equal(demo({...fixture,verified:true}).ok,false);
console.log("Compiled WASM Shield: five fictional boundary scenarios passed");

const chinese=v=>JSON.parse(demo_shield_chinese_json(JSON.stringify(v)));
for(const scenario of ["deadline_conflict","missing_evidence","partial_refund","feasible_task","uncertain_task"]){
  const r=chinese({...fixture,scenario});
  assert.equal(r.ok,true);assert.equal(r.report.synthetic_only,true);
  assert.ok(r.report.text.includes("未认定违法"));
}
assert.ok(chinese({...fixture,scenario:"missing_evidence"}).report.text.includes("经济有效时薪：待核实（不是零）"));
assert.ok(chinese({...fixture,scenario:"partial_refund"}).report.text.includes("批准退款尚未匹配：30.00元"));
assert.equal(chinese({...fixture,mode:"real"}).ok,false);
console.log("Compiled WASM Chinese reports: five scenarios plus unknown/refund/real-mode checks passed");

const expose=v=>JSON.parse(demo_expose_json(JSON.stringify(v)));
const {viewFor,requestFor}=await import(pathToFileURL(resolve("docs/public-preview/expose-view.mjs")).href);
for(const scenario of ["recruitment_fee","pay_promise","refund_unverified","partial_refund","target_met"]){
  const result=expose(requestFor(scenario));assert.equal(result.ok,true);
  const view=viewFor(result,scenario);assert.equal(view.facts.length,6);assert.ok(view.evidence.length>0);
}
const partial=expose(requestFor("partial_refund")).report;
assert.equal(partial.observed_unreturned_fen,1700000);assert.equal(partial.target_remaining_fen,1200000);assert.equal(partial.procedure_closed,true);
const unverified=expose(requestFor("refund_unverified")).report;
assert.equal(unverified.observed_unreturned_fen,null);assert.equal(unverified.matched_to_target_fen,null);
assert.equal(expose(requestFor("target_met")).report.observed_unreturned_fen,500000);
assert.equal(expose(requestFor("pay_promise")).report.monthly_base_difference_fen,400000);
assert.equal(expose({...requestFor("partial_refund"),mode:"real"}).ok,false);
assert.equal(expose({...requestFor("partial_refund"),amount_fen:1}).ok,false);
console.log("Compiled WASM Expose: five fictional journeys, view mapping and input boundaries passed");

const journey=await import(pathToFileURL(resolve("docs/public-preview/worker-journey-view.mjs")).href);
for(const [scenario,received,remaining,unreturned] of [["partial","3,000 元","9,000 元","17,000 元"],["unverified","3,000 元","待核实","待核实"],["met","12,000 元","0 元","8,000 元"]]){
  const result=JSON.parse(demo_worker_journey_json(JSON.stringify(journey.requestFor(scenario))));
  const v=journey.viewFor(result,scenario);
  assert.equal(v.received,received);assert.equal(v.remaining,remaining);assert.equal(v.unreturned,unreturned);
}
assert.equal(JSON.parse(demo_worker_journey_json(JSON.stringify({...journey.requestFor("partial"),mode:"real"}))).ok,false);
console.log("Compiled WASM worker journey: same three reviewed synthetic snapshots, unknown preserved");
