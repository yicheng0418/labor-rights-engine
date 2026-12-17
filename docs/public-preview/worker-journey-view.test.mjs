import test from "node:test";
import assert from "node:assert/strict";
import {viewFor,requestFor,stages} from "./worker-journey-view.mjs";
const row=(scenario)=>({ok:true,report:{scenario,synthetic_only:true,real_service_authorized:false,legal_entitlement_fen:null,
  closed_route:true,fee_fen:2000000,target_fen:1200000,
  matched_receipts_fen:scenario==="met"?1200000:300000,
  remaining_target_fen:scenario==="unverified"?null:scenario==="met"?0:900000,
  observed_unreturned_fen:scenario==="unverified"?null:scenario==="met"?800000:1700000,
  progress:scenario==="unverified"?"unknown":scenario,next:scenario==="unverified"?"verify_cash":scenario==="met"?"target_met":"follow_up_unmet_target"}});
test("three fixed choices",()=>{assert.deepEqual(stages,["partial","unverified","met"]);assert.throws(()=>requestFor("personal"));assert.deepEqual(requestFor("partial"),{schema_version:"1",mode:"synthetic_fixture",scenario:"partial"});});
test("partial",()=>{const v=viewFor(row("partial"),"partial");assert.equal(v.received,"3,000 元");assert.equal(v.remaining,"9,000 元");assert.equal(v.unreturned,"17,000 元");assert.ok(v.closure.includes("结案不等于"));});
test("known subtotal and unknown not zero",()=>{const v=viewFor(row("unverified"),"unverified");assert.equal(v.received,"3,000 元");assert.equal(v.remaining,"待核实");assert.equal(v.unreturned,"待核实");assert.ok(v.action.includes("银行"));});
test("met not total recovery",()=>{const v=viewFor(row("met"),"met");assert.equal(v.received,"12,000 元");assert.equal(v.remaining,"0 元");assert.equal(v.unreturned,"8,000 元");assert.equal(v.button,null);assert.ok(v.closure.includes("不代表"));});
test("reject stale unsafe or contradictory results",()=>{
  for(const change of [{scenario:"met"},{synthetic_only:false},{real_service_authorized:true},{legal_entitlement_fen:0},{remaining_target_fen:0},{progress:"met"},{matched_receipts_fen:NaN},{fee_fen:null},{target_fen:undefined},{observed_unreturned_fen:-1}]){
    const r=row("partial");Object.assign(r.report,change);assert.throws(()=>viewFor(r,"partial"));
  }
  const r=row("unverified");r.report.remaining_target_fen=900000;assert.throws(()=>viewFor(r,"unverified"));assert.throws(()=>viewFor({ok:false},"partial"));
});
