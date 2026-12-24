"""Bounded, conditional, synthetic evidence planning. No legal inference."""
from dataclasses import dataclass
from functools import lru_cache

@dataclass(frozen=True)
class Question:
    id: str
    cost: tuple[int, int, int]  # time, money, disclosure: synthetic additive units
    access: str = 'available'
    safety: str = 'clear'
    controller: str = 'self'

@dataclass(frozen=True)
class Scenario:
    id: str
    answers: tuple[str, ...]  # one joint answer vector, not independent marginals
    lo: int
    hi: int  # observed allocation range, not debt

@dataclass(frozen=True)
class Plan:
    question: str | None
    width: int
    cost: tuple[int, int, int]  # componentwise worst path, not necessarily same branch
    branches: tuple[tuple[str, 'Plan'], ...] = ()


def plan(scenarios, questions, budget, *, depth=2, forbidden_pairs=()):
    """Return best conditional worst-width plan under hard per-path budgets.
    Voluntary stop always retains current range; guaranteed improvement is zero.
    A finite scenario cover and truthful substantive answers are assumptions.
    Tie-break: width, worst time, money, disclosure, then stable question ID.
    """
    s, q = tuple(scenarios), tuple(questions)
    def nat(x): return type(x) is int and x >= 0
    def cost_ok(x): return len(x)==3 and all(nat(v) for v in x)
    if not s or len(s)>64 or len(q)>8 or type(depth) is not int or not 0<=depth<=3 or not cost_ok(budget):
        raise ValueError('prototype limit or budget')
    if len({x.id for x in s})!=len(s) or len({x.id for x in q})!=len(q): raise ValueError('duplicate ID')
    if any(not x.id or len(x.answers)!=len(q) or any(not a or a=='NO_ANSWER' for a in x.answers) or not nat(x.lo) or not nat(x.hi) or x.lo>x.hi for x in s): raise ValueError('invalid scenario')
    if any(not x.id or not cost_ok(x.cost) or x.access not in ('available','uncertain','inaccessible') or x.safety not in ('clear','unknown','unsafe') or x.controller not in ('self','third_party','employer','other') for x in q): raise ValueError('invalid question')
    names={x.id for x in q}; forbidden=set()
    for a,b in forbidden_pairs:
        if a==b or a not in names or b not in names: raise ValueError('invalid pair')
        forbidden.add(frozenset((a,b)))
    eligible=tuple(i for i,x in enumerate(q) if x.access=='available' and x.safety=='clear' and x.controller in ('self','third_party'))
    def width(ix): return max(s[i].hi for i in ix)-min(s[i].lo for i in ix)
    def rank(p): return (p.width,*p.cost,p.question is not None,p.question or '')
    @lru_cache(None)
    def search(ix, used, left, d):
        stop=Plan(None,width(ix),(0,0,0))
        # Keep nondominated alternatives: a locally narrower answer branch can
        # be irrelevant to the global worst width yet cost more.
        candidates=[stop]
        if d:
            for j in eligible:
                if j in used or any(frozenset((q[j].id,q[k].id)) in forbidden for k in used) or any(a>b for a,b in zip(q[j].cost,left)): continue
                groups={}
                for i in ix: groups.setdefault(s[i].answers[j],[]).append(i)
                if len(groups)<2: continue
                rem=tuple(a-b for a,b in zip(left,q[j].cost))
                branches=[(a,search(tuple(v),tuple(sorted((*used,j))),rem,d-1)) for a,v in sorted(groups.items())]
                # Combine nondominated child policies (bounded research fixtures).
                from itertools import product
                for children in product(*(v for _,v in branches)):
                    w=max(p.width for p in children)
                    c=tuple(q[j].cost[k]+max(p.cost[k] for p in children) for k in range(3))
                    candidates.append(Plan(q[j].id,w,c,tuple((a,p) for (a,_),p in zip(branches,children))))
                    if len(candidates)>2048: raise ValueError('plan frontier capacity; abstain')
        unique={}
        for p in candidates: unique.setdefault((p.width,p.cost),p)
        vals=list(unique.values())
        return tuple(p for p in vals if not any(o is not p and o.width<=p.width and all(a<=b for a,b in zip(o.cost,p.cost)) and (o.width<p.width or o.cost!=p.cost) for o in vals))
    return min(search(tuple(range(len(s))),(),tuple(budget),depth),key=rank)


def from_allocations(specs, target, solve):
    """Build scenarios from explicit alternative 002 constraint sets.
    Contradiction is surfaced, not silently removed. Target is observed cash.
    """
    out=[]
    for id,answers,payments,buckets in specs:
        ranges=solve(payments,buckets,scope_confirmed=True)
        if ranges is None or target not in ranges: raise ValueError('contradictory or missing target scenario: '+id)
        out.append(Scenario(id,tuple(answers),*ranges[target]))
    return tuple(out)


def observe(scenarios, questions, question_id, answer):
    """No answer leaves all scenarios; an unmodelled answer requires revision."""
    s,q=tuple(scenarios),tuple(questions)
    matches=[i for i,x in enumerate(q) if x.id==question_id]
    if len(matches)!=1: raise ValueError('unknown or duplicate question')
    if answer is None or answer=='NO_ANSWER': return s
    result=tuple(x for x in s if x.answers[matches[0]]==answer)
    if not result: raise ValueError('unmodelled answer: revise evidence, do not infer')
    return result
