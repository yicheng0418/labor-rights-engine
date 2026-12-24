import unittest
from dataclasses import replace
from itertools import product
from evidence_policy import World,Question,evaluate,frontier,fixture

class Tests(unittest.TestCase):
    def setUp(self): self.w,self.q=fixture()
    def test_fixture(self):
        es,ids=frontier(self.w,self.q)
        self.assertEqual(ids,('contract','payment_period'))
        self.assertEqual(es[0].conditional_gain,(1,0))
        self.assertEqual(es[1].conditional_gain,(1,1))
    def test_no_answer(self):
        self.assertEqual(evaluate(self.w,self.q[0]).guaranteed_gain,(0,0))
    def test_unknown_access(self):
        self.assertEqual(evaluate(self.w,self.q[2]).status,'check_access_first')
        self.assertNotIn('payslip',frontier(self.w,self.q)[1])
    def test_employer_and_sensitive(self):
        for i in (3,5): self.assertIsNone(evaluate(self.w,self.q[i]).conditional_gain)
    def test_no_value(self):
        self.assertEqual(evaluate(self.w,self.q[4]).conditional_gain,(0,0))
    def test_duplicate_decision_world(self):
        q=self.q[0]; w=self.w+(World('E',self.w[0].decisions),)
        self.assertEqual(evaluate(w,replace(q,answers=q.answers+(('E',('changed',)),))).conditional_gain,evaluate(self.w,q).conditional_gain)
    def test_missing_mapping(self):
        with self.assertRaises(ValueError): evaluate(self.w,replace(self.q[0],answers=self.q[0].answers[:-1]))
    def test_overlapping_answers(self):
        q=replace(self.q[0],answers=tuple((w.id,('shared',w.id)) for w in self.w))
        self.assertEqual(evaluate(self.w,q).conditional_gain,(0,0))
    def test_dominance(self):
        q=replace(self.q[0],id='costlier',burden=(2,1,1))
        self.assertEqual(frontier(self.w,(self.q[0],q))[1],('contract',))
    def test_duplicate_question(self):
        with self.assertRaises(ValueError): frontier(self.w,(self.q[0],self.q[0]))
    def test_unsafe_even_perfect(self):
        q=replace(self.q[2],access='available',safety='unsafe')
        self.assertEqual(frontier(self.w,(q,))[1],())
    def test_oracle(self):
        # Exhaustive overlapping answer mappings for four worlds, two labels.
        checks=0
        for opts in product((('a',),('b',),('a','b')),repeat=4):
            q=replace(self.q[0],answers=tuple(zip('ABCD',opts)))
            want=[]
            for i in range(2):
                all_labels={w.decisions[i] for w in self.w}
                survivors=[{w.decisions[i] for w,a in zip(self.w,opts) if label in a} for label in ('a','b')]
                want.append(len(all_labels)-max(map(len,survivors)))
            self.assertEqual(evaluate(self.w,q).conditional_gain,tuple(want));checks+=1
        self.assertEqual(checks,81)

if __name__=='__main__': unittest.main(verbosity=2)
