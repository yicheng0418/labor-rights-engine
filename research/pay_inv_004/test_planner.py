import unittest
from itertools import product
from dataclasses import replace
from planner import Question,Scenario,plan,from_allocations,observe
from allocation import Payment,Bucket,solve

class Tests(unittest.TestCase):
    def setUp(self):
        self.q=(Question('a',(1,0,1)),Question('b',(1,0,1)))
        self.s=tuple(Scenario(str(i)+str(j),(str(i),str(j)),100*(i^j),100*(i^j)) for i,j in product(range(2),repeat=2))
    def test_xor(self):
        self.assertEqual(plan(self.s,self.q,(2,0,2),depth=1).width,100)
        p=plan(self.s,self.q,(2,0,2));self.assertEqual((p.width,p.cost),(0,(2,0,2)))
    def test_budget(self): self.assertIsNone(plan(self.s,self.q,(2,0,1)).question)
    def test_pair(self): self.assertEqual(plan(self.s,self.q,(2,0,2),forbidden_pairs=[('a','b')]).width,100)
    def test_safety(self): self.assertEqual(plan(self.s,(self.q[0],replace(self.q[1],safety='unknown')),(2,0,2)).width,100)
    def test_access(self): self.assertIsNone(plan(self.s,(self.q[0],replace(self.q[1],access='uncertain')),(2,0,2)).question)
    def test_controller(self): self.assertIsNone(plan(self.s,(self.q[0],replace(self.q[1],controller='employer')),(2,0,2)).question)
    def test_adaptive(self):
        q=(Question('a',(1,0,0)),self.q[1],Question('c',(1,0,1)))
        s=tuple(Scenario(str(i)+str(j),(str(i),str(j) if i==0 else '-',str(j) if i==1 else '-'),100*j,100*j) for i,j in product(range(2),repeat=2))
        p=plan(s,q,(2,0,2)); self.assertEqual(p.width,0);self.assertEqual(p.question,'a');self.assertEqual({x.question for _,x in p.branches},{'b','c'})
    def test_overlap_joint(self):
        s=(Scenario('a',('same','x'),0,0),Scenario('b',('same','y'),100,100),Scenario('c',('different','x'),100,100))
        self.assertEqual(plan(s,self.q,(2,0,2)).width,0)
    def test_nonunique_ranges(self):
        s=(Scenario('a',('x',),0,50),Scenario('b',('y',),20,90))
        self.assertEqual(plan(s,self.q[:1],(1,0,1)).width,70)
    def test_invalid(self):
        with self.assertRaises(ValueError): plan(self.s+self.s,self.q,(2,0,2))
        with self.assertRaises(ValueError): plan(self.s,self.q,(2,0,2),forbidden_pairs=[('a','x')])
    def test_no_substantive_answer(self):
        with self.assertRaises(ValueError): plan((Scenario('x',('NO_ANSWER',),0,100),),self.q[:1],(1,0,1))
    def test_allocation(self):
        buckets=(Bucket('jan','worker'),Bucket('feb','worker'),Bucket('unknown','worker'))
        fixed=Payment('p1','employer','worker',500000,(('jan',500000,500000),))
        specs=[]
        for i,j in product(range(2),repeat=2):
            # two independently answered synthetic facts; together identify attribution
            paid=700000 if i^j else 0
            p=Payment('p2','employer','worker',700000,(('feb',paid,paid),('jan',700000-paid,700000-paid)))
            specs.append((str(i)+str(j),(str(i),str(j)),(fixed,p),buckets))
        s=from_allocations(specs,'feb',solve)
        self.assertEqual(plan(s,self.q,(2,0,2),depth=1).width,700000)
        self.assertEqual(plan(s,self.q,(2,0,2)).width,0)
    def test_conflict(self):
        p=Payment('p','e','w',100,(('b',100,100),)); b=Bucket('b','w',0,50)
        with self.assertRaises(ValueError): from_allocations([('x',(),(p,),(b,))],'b',solve)
    def test_voluntary_stop(self):
        self.assertEqual(observe(self.s,self.q,'a','NO_ANSWER'),self.s)
        self.assertEqual(len(observe(self.s,self.q,'a','0')),2)
        with self.assertRaises(ValueError): observe(self.s,self.q,'a','unmodelled')
    def test_cross_ledger(self):
        b=tuple(Bucket(k,'w') for k in ('jan','feb','reimbursement','unknown'))
        specs=[]
        for month,mixed in product(('jan','feb'),(False,True)):
            refund=200000 if mixed else 0
            p=Payment('p','e','w',700000,((month,700000-refund,700000-refund),('reimbursement',refund,refund)))
            specs.append((month+str(mixed),(month,str(mixed)),(p,),b))
        s=from_allocations(specs,'feb',solve)
        self.assertEqual(plan(s,self.q,(2,0,2),depth=0).width,700000)
        p=plan(s,self.q,(2,0,2),depth=1)
        self.assertEqual((p.question,p.width),('a',200000))
        self.assertEqual(plan(s,self.q,(2,0,2)).width,0)
    def test_oracle(self):
        # Independent brute-force depth-two decision tree on all binary target vectors.
        def brute(s,qs,depth):
            w=max(x.hi for x in s)-min(x.lo for x in s)
            if depth:
                for i in qs:
                    groups={a:tuple(x for x in s if x.answers[i]==a) for a in {x.answers[i] for x in s}}
                    w=min(w,max(brute(v,tuple(j for j in qs if j!=i),depth-1) for v in groups.values()))
            return w
        n=0
        for values in product(range(2),repeat=4):
            for d in range(3):
                s=tuple(replace(x,lo=v,hi=v) for x,v in zip(self.s,values))
                self.assertEqual(plan(s,self.q,(2,0,2),depth=d).width,brute(s,(0,1),d));n+=1
        self.assertEqual(n,48)
if __name__=='__main__': unittest.main(verbosity=2)
