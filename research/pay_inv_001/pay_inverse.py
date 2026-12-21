"""PAY-INV-001: synthetic, exact integer-fen interval identification.
No legal rules, identity verification, network or real case processing.
Model is conditional: one matched payer/period, complete classified transfers,
base + variable - deductions - residual = receipt. Residual is not legal debt.
"""
from dataclasses import dataclass
from itertools import product
import unittest

@dataclass(frozen=True)
class Interval:
    lo: int
    hi: int | None = None  # None = unbounded above
    def __post_init__(self):
        if type(self.lo) is not int or self.lo < 0 or (self.hi is not None and (type(self.hi) is not int or self.hi < self.lo)):
            raise ValueError('invalid nonnegative integer-fen interval')

NAMES = ('base', 'variable', 'deductions', 'residual')
SIGNS = (1, 1, -1, -1)

def solve(receipt: int, bounds: tuple[Interval, ...], *, matched_scope: bool) -> tuple[Interval, ...] | None:
    """Exact marginal extrema for one integer linear equation and box bounds.
    None = inconsistent constraints; unmatched scope raises instead of solving.
    Marginal ranges do not imply that all combinations are jointly feasible.
    """
    if matched_scope is not True:
        raise ValueError('payment scope not established')
    if type(receipt) is not int or receipt < 0 or len(bounds) != 4 or not all(isinstance(b, Interval) for b in bounds):
        raise ValueError('invalid inputs')
    def sum_range(indices):
        terms = [(bounds[j].lo, bounds[j].hi) if SIGNS[j] == 1 else (None if bounds[j].hi is None else -bounds[j].hi, -bounds[j].lo) for j in indices]
        return tuple(None if any(t[k] is None for t in terms) else sum(t[k] for t in terms) for k in (0,1))
    lo, hi = sum_range(range(4))
    if (lo is not None and receipt < lo) or (hi is not None and receipt > hi):
        return None
    output = []
    for i,b in enumerate(bounds):
        lo,hi = sum_range(j for j in range(4) if j != i)
        a,z = (None if hi is None else receipt-hi, None if lo is None else receipt-lo) if SIGNS[i]==1 else (None if lo is None else lo-receipt, None if hi is None else hi-receipt)
        lower = b.lo if a is None else max(b.lo,a)
        upper = b.hi if z is None else z if b.hi is None else min(b.hi,z)
        output.append(Interval(lower,upper))
    return tuple(output)

class Tests(unittest.TestCase):
    def test_exhaustive_finite_oracle(self):
        intervals = [Interval(a,b) for a in range(3) for b in range(a,3)]
        checks=0
        for bounds in product(intervals,repeat=4):
            worlds=list(product(*(range(b.lo,b.hi+1) for b in bounds)))
            for y in range(5):
                feasible=[w for w in worlds if sum(s*v for s,v in zip(SIGNS,w))==y]
                want=tuple(Interval(min(w[i] for w in feasible),max(w[i] for w in feasible)) for i in range(4)) if feasible else None
                self.assertEqual(solve(y,bounds,matched_scope=True),want)
                checks+=1
        self.assertEqual(checks,6480)
    def test_unbounded(self):
        self.assertEqual(solve(550000,(Interval(0),)*4,matched_scope=True),(Interval(0),)*4)
    def test_fixed_base(self):
        self.assertEqual(solve(550000,(Interval(600000,600000),Interval(0,0),Interval(0),Interval(0)),matched_scope=True), (Interval(600000,600000),Interval(0,0),Interval(0,50000),Interval(0,50000)))
    def test_known_deduction(self):
        self.assertEqual(solve(550000,(Interval(600000,600000),Interval(0,0),Interval(20000,20000),Interval(0)),matched_scope=True)[3],Interval(30000,30000))
    def test_conflict(self):
        self.assertIsNone(solve(550000,(Interval(600000,600000),Interval(0,0),Interval(0,0),Interval(0,0)),matched_scope=True))
    def test_scope_gate(self):
        with self.assertRaises(ValueError): solve(550000,(Interval(0),)*4,matched_scope=False)
    def test_invalid(self):
        for val in (-1,1.2,True):
            with self.assertRaises(ValueError): solve(val,(Interval(0),)*4,matched_scope=True)
        with self.assertRaises(ValueError): Interval(2,1)
    def test_unbounded_one_side(self):
        self.assertEqual(solve(10,(Interval(0),Interval(0,0),Interval(3,3),Interval(0,0)),matched_scope=True)[0],Interval(13,13))
    def test_marginals_not_joint(self):
        b=(Interval(600,600),Interval(0,0),Interval(0),Interval(0))
        result=solve(550,b,matched_scope=True)
        self.assertEqual(result[2:],(Interval(0,50),Interval(0,50)))
        self.assertNotEqual(600-result[2].hi-result[3].hi,550)
    def test_evidence_monotonicity(self):
        before=solve(550,(Interval(600,600),Interval(0,0),Interval(0),Interval(0)),matched_scope=True)
        after=solve(550,(Interval(600,600),Interval(0,0),Interval(20,20),Interval(0)),matched_scope=True)
        for a,b in zip(after,before):
            self.assertGreaterEqual(a.lo,b.lo)
            if b.hi is not None: self.assertLessEqual(a.hi,b.hi)

if __name__ == '__main__':
    unittest.main(verbosity=2)
