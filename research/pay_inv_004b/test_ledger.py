import unittest
from dataclasses import replace
from itertools import product
from ledger import Key,Fact,Link,reconcile

class Tests(unittest.TestCase):
    def setUp(self):
        self.a=Key('w','e','2026-01','CNY','bank','net','SH');self.b=replace(self.a,metric='payroll',basis='gross');self.c=replace(self.a,metric='tax',basis='declared')
        self.f=Fact('bank',self.a,850000,850000);self.s=Fact('support',self.b,0,None);self.l=Link('bridge',self.b,self.a,150000,150000,('support',),True)
    def calc(self, facts, links=(), **kw): return reconcile((self.a,self.b,self.c),facts,links,**kw)[0]
    def test_no_implicit_equality(self): self.assertEqual(self.calc((self.f,))[self.b]['range'],(0,None))
    def test_bridge(self): self.assertEqual(self.calc((self.f,self.s),(self.l,))[self.b]['range'],(1000000,1000000))
    def test_withdraw(self): self.assertEqual(self.calc((self.f,self.s),(self.l,),withdrawn=('support',))[self.b]['range'],(0,None))
    def test_reported(self): self.assertEqual(self.calc((replace(self.f,status='reported'),))[self.a]['range'],(0,None))
    def test_unapproved(self): self.assertEqual(self.calc((self.f,self.s),(replace(self.l,reviewed=False),))[self.b]['range'],(0,None))
    def test_conflict_isolated(self):
        r=self.calc((self.f,self.s,Fact('gross',self.b,900000,900000),Fact('tax',self.c,990000,990000)),(self.l,));self.assertEqual(r[self.a]['state'],'conflict');self.assertEqual(r[self.c]['range'],(990000,990000))
    def test_conflicting_support_dependency(self):
        r=self.calc((self.f,Fact('t1',self.c,100,100),Fact('t2',self.c,200,200)),(replace(self.l,supports=('t1',)),))
        self.assertTrue(all(x['state']=='conflict' for x in r.values()))
    def test_cross_period(self):
        b=replace(self.b,period='2026-02')
        with self.assertRaises(ValueError): reconcile((self.a,b),(self.f,),(replace(self.l,left=b,supports=('bank',)),))
    def test_revision(self): self.assertEqual(self.calc((self.f,Fact('new',self.a,840000,840000)),withdrawn=('bank',))[self.a]['range'],(840000,840000))
    def test_unknown_withdrawal(self):
        with self.assertRaises(ValueError): self.calc((self.f,),withdrawn=('missing',))
    def test_duplicate(self):
        with self.assertRaises(ValueError): self.calc((self.f,self.f))
    def test_signed_offset(self): self.assertEqual(self.calc((self.f,self.s),(replace(self.l,lo=-100,hi=-50),))[self.b]['range'],(849900,849950))
    def test_oracle(self):
        checks=0
        for al,ah,bl,bh in product(range(3),repeat=4):
            if al>ah or bl>bh: continue
            for low,high in ((-2,-1),(-1,1),(0,0),(1,2)):
                fs=(Fact('a',self.a,al,ah),Fact('b',self.b,bl,bh));link=replace(self.l,lo=low,hi=high,supports=('a','b'))
                r=self.calc(fs,(link,)); worlds=[(a,b) for a in range(al,ah+1) for b in range(bl,bh+1) if low<=b-a<=high]
                for k,i in ((self.a,0),(self.b,1)):
                    want=(min(w[i] for w in worlds),max(w[i] for w in worlds)) if worlds else None
                    self.assertEqual(r[k]['range'],want)
                checks+=1
        self.assertEqual(checks,144)
if __name__=='__main__': unittest.main(verbosity=2)
