import {test} from "node:test";
import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {requestFor,viewFor} from "./expose-view.mjs";
const fixture={ok:true,report:{scenario:"refund_unverified",synthetic_only:true,legal_determination:false,real_service_authorized:false,verified_claim_fen:null,fee_fen:2000000,observed_unreturned_fen:null,monthly_base_difference_fen:null,target_fen:1500000,matched_to_target_fen:null,target_remaining_fen:null,progress:"unknown",procedure_closed:true,evidence_to_review:["核对实际银行到账或支付凭证"]}};
test("fixed selector only",()=>{assert.deepEqual(requestFor("partial_refund"),{schema_version:"1",mode:"synthetic_fixture",scenario:"partial_refund"});assert.throws(()=>requestFor("real"));});
test("unknown displayed rather than zero",()=>{const v=viewFor(fixture,"refund_unverified");assert.equal(v.facts[1][1],"待核实（不是零）");assert.match(v.progress,/办结记录.*待核实/);});
test("reject mismatched and non-synthetic responses",()=>{assert.throws(()=>viewFor(fixture,"target_met"));for(const field of ["synthetic_only","legal_determination","real_service_authorized"]){const x=structuredClone(fixture);x.report[field]=!x.report[field];assert.throws(()=>viewFor(x,"refund_unverified"));}});
test("reject missing amounts or undefined progress",()=>{const x=structuredClone(fixture);delete x.report.fee_fen;assert.throws(()=>viewFor(x,"refund_unverified"));x.report.fee_fen=1;x.report.progress="toString";assert.throws(()=>viewFor(x,"refund_unverified"));});
test("page has no text entry, form, or external scripts",()=>{const h=readFileSync(new URL("./expose-demo.html",import.meta.url),"utf8");assert.doesNotMatch(h,/<(?:input|textarea|form)\b/i);assert.doesNotMatch(h,/<script[^>]+src=["']https?:/i);assert.match(h,/form-action 'none'/);assert.equal((h.match(/data-scenario=/g)||[]).length,5);});

test("two relevant figures first, other details on demand",()=>{const v=viewFor(fixture,"refund_unverified");assert.equal(v.primary.length,2);assert.equal(v.other.length,4);assert.equal(v.primary[0][0],"匹配目标的实际到账");const x=structuredClone(fixture);x.report.scenario="pay_promise";assert.equal(viewFor(x,"pay_promise").primary[0][0],"同口径月基薪差额");});
