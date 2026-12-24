import unittest
from itertools import product
from allocation import Payment as P, Bucket as B, solve

def run(p,b): return solve(p,b,scope_confirmed=True)
class Tests(unittest.TestCase):
    def test_maternity(self):
        p=[P('fund','fund','worker',2370000,(('allowance',2370000,2370000),)),P('advance','firm','worker',2370000,(('allowance',2370000,2370000),)),P('topup','firm','worker',1580000,(('topup',1580000,1580000),)),P('repay','fund','firm',2370000,(('reimburse',2370000,2370000),))]
        self.assertEqual(run(p,[B('allowance','worker'),B('topup','worker'),B('reimburse','firm')]),{'allowance':(4740000,4740000),'topup':(1580000,1580000),'reimburse':(2370000,2370000)})
    def test_cross_period(self):
        p=[P('1','firm','worker',500000,(('jan',500000,500000),)),P('2','firm','worker',700000,(('jan',0,700000),('feb',0,700000),('unknown',0,700000)))]
        self.assertEqual(run(p,[B('jan','worker'),B('feb','worker'),B('unknown','worker')]),{'jan':(500000,1200000),'feb':(0,700000),'unknown':(0,700000)})
    def test_global_constraint(self):
        p=[P('1','firm','worker',500,(('jan',0,500),('feb',0,500))),P('2','firm','worker',700,(('jan',0,700),('feb',0,700)))]
        self.assertEqual(run(p,[B('jan','worker',600,600),B('feb','worker')]),{'jan':(600,600),'feb':(600,600)})
    def test_conflict(self):
        self.assertIsNone(run([P('1','firm','worker',500,(('jan',0,500),))],[B('jan','worker',600)]))
    def test_unknown(self):
        self.assertEqual(run([P('1','firm','worker',500,(('unknown',0,500),))],[B('unknown','worker'),B('jan','worker')]),{'unknown':(500,500),'jan':(0,0)})
    def test_overpayment_visible(self):
        self.assertEqual(run([P('1','firm','worker',700,(('jan',0,700),))],[B('jan','worker')])['jan'],(700,700))
    def test_duplicate(self):
        p=P('1','firm','worker',500,(('jan',0,500),))
        with self.assertRaises(ValueError): run([p,p],[B('jan','worker')])
    def test_recipient_mismatch(self):
        with self.assertRaises(ValueError): run([P('1','fund','firm',500,(('jan',0,500),))],[B('jan','worker')])
    def test_scope_gate(self):
        with self.assertRaises(ValueError): solve([],[],scope_confirmed=False)
    def test_no_allowed_edge(self):
        self.assertIsNone(run([P('1','firm','worker',1,())],[]))
    def test_exhaustive_oracle(self):
        checks=0
        for a,b,cap,minimum in product(range(4),repeat=4):
            for restricted in (False,True):
                p=[P('a','firm','worker',a,(('x',0,a),('y',0,a))),P('b','firm','worker',b,(('x',0,0 if restricted else b),('y',0,b)))]
                worlds=[(i+j,a+b-i-j) for i in range(a+1) for j in range((0 if restricted else b)+1) if minimum<=i+j<=cap]
                if minimum>cap: continue
                want={k:(min(w[i] for w in worlds),max(w[i] for w in worlds)) for i,k in enumerate(('x','y'))} if worlds else None
                self.assertEqual(run(p,[B('x','worker',minimum,cap),B('y','worker')]),want)
                checks+=1
        self.assertEqual(checks,320)
if __name__=='__main__': unittest.main(verbosity=2)
