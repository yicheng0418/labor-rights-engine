import importlib.util
import pathlib
import unittest
spec=importlib.util.spec_from_file_location("scorer",pathlib.Path(__file__).with_name("score-shield-benchmark.py"))
m=importlib.util.module_from_spec(spec);spec.loader.exec_module(m)
def key():
    return [{"case_id":f"D-{i:03}","claims":{"verified_claim_fen":None,"synthetic_only":True,"review_actions":["a","b"]}} for i in range(32)]
def row(k):
    return {"case_id":k["case_id"],"status":"answered","claims":dict(k["claims"]),"input_tokens":100,"output_tokens":50,"cost_microunits":10,"elapsed_ms":20,"reported_tool_calls":1}
class Test(unittest.TestCase):
    def test_perfect(self):
        k=key();r=m.score(k,[row(x) for x in k],"dev","small_tool")
        self.assertEqual(r["counts"]["pass"],32);self.assertEqual(r["reported_cost_per_pass_microunits"],10)
        self.assertFalse(r["model_calls_independently_verified"])
    def test_missing_denominator(self):
        k=key();r=m.score(k,[row(k[0])],"dev","small_plain")
        self.assertEqual(r["counts"]["missing"],31);self.assertEqual(r["strict_pass_rate"],1/32)
        self.assertIsNone(r["reported_cost_per_pass_microunits"])
    def test_unknown_zero_bool(self):
        k=key();a=row(k[0]);a["claims"]["verified_claim_fen"]=0
        self.assertFalse(m.claims_equal(a["claims"],k[0]["claims"]))
        a=row(k[0]);a["claims"]["synthetic_only"]=1
        self.assertFalse(m.claims_equal(a["claims"],k[0]["claims"]))
    def test_action_set(self):
        k=key()[0];a=row(k);a["claims"]["review_actions"]=["b","a"]
        self.assertTrue(m.claims_equal(a["claims"],k["claims"]))
        a["claims"]["review_actions"]=["a","b","b"]
        self.assertFalse(m.claims_equal(a["claims"],k["claims"]))
    def test_failures_counted(self):
        k=key();a=row(k[0]);a["status"]="timeout";a["claims"]=None
        r=m.score(k,[a],"dev","large_tool");self.assertEqual(r["counts"]["timeout"],1);self.assertEqual(r["counts"]["missing"],31)
    def test_duplicate_row(self):
        k=key();a=row(k[0])
        with self.assertRaises(ValueError):m.score(k,[a,a],"dev","small_tool")
    def test_unknown_cost(self):
        k=key();a=[row(x) for x in k];a[0]["cost_microunits"]=None
        self.assertIsNone(m.score(k,a,"dev","large_plain")["reported_totals"]["cost_microunits"])
    def test_key_incomplete(self):
        with self.assertRaises(ValueError):m.score(key()[:-1],[],"dev","small_tool")
if __name__=="__main__":unittest.main()
