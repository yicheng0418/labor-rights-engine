"""Finite synthetic decision-ambiguity experiment; no probabilities or legal advice."""
from dataclasses import dataclass
from itertools import product

@dataclass(frozen=True)
class World:
    id: str
    decisions: tuple[str, ...]  # distinct decision-relevant signatures per target

@dataclass(frozen=True)
class Question:
    id: str
    # For each world, every possible substantive answer; overlapping allowed.
    answers: tuple[tuple[str, tuple[str, ...]], ...]
    controller: str  # self, third_party, employer, other
    access: str  # available, uncertain, inaccessible
    safety: str  # clear, unknown, unsafe
    burden: tuple[int, int, int]  # synthetic time, money, disclosure (not summed)

@dataclass(frozen=True)
class Evaluation:
    id: str
    status: str
    conditional_gain: tuple[int, ...] | None
    guaranteed_gain: tuple[int, ...] | None
    burden: tuple[int, int, int]


def evaluate(worlds, question):
    worlds = tuple(worlds)
    if not worlds or len({w.id for w in worlds}) != len(worlds):
        raise ValueError('empty or duplicate worlds')
    n = len(worlds[0].decisions)
    if not n or any(len(w.decisions) != n or not w.id or any(not d for d in w.decisions) for w in worlds):
        raise ValueError('invalid signatures')
    q = question
    if (not q.id or q.controller not in ('self','third_party','employer','other')
        or q.access not in ('available','uncertain','inaccessible')
        or q.safety not in ('clear','unknown','unsafe') or len(q.burden) != 3
        or any(type(x) is not int or x < 0 for x in q.burden)):
        raise ValueError('invalid question')
    mapping = dict(q.answers)
    if len(mapping) != len(q.answers) or set(mapping) != {w.id for w in worlds}:
        raise ValueError('answer coverage mismatch')
    if any(not a or len(set(a)) != len(a) or any(not s or s == 'NO_ANSWER' for s in a) for a in mapping.values()):
        raise ValueError('invalid substantive answers')
    if q.safety != 'clear' or q.controller in ('employer','other') or q.access == 'inaccessible':
        return Evaluation(q.id,'defer_or_safe_referral',None,None,q.burden)
    def ambiguity(ws):
        return tuple(len({w.decisions[i] for w in ws})-1 for i in range(n))
    base = ambiguity(worlds)
    labels = {a for options in mapping.values() for a in options}
    branches = [ambiguity([w for w in worlds if a in mapping[w.id]]) for a in labels]
    gain = tuple(base[i]-max(b[i] for b in branches) for i in range(n))
    # Voluntary refusal, unavailable or unreliable answer retains all worlds.
    # Even available evidence does not guarantee a user answer.
    return Evaluation(q.id,'optional' if q.access=='available' else 'check_access_first',gain,(0,)*n,q.burden)


def frontier(worlds, questions):
    """Pareto front within available voluntary questions; no arbitrary weights."""
    worlds, questions = tuple(worlds), tuple(questions)
    if len({q.id for q in questions}) != len(questions):
        raise ValueError('duplicate question id')
    evaluations = tuple(evaluate(worlds,q) for q in questions)
    candidates = [e for e in evaluations if e.status=='optional' and any(e.conditional_gain)]
    def dominates(a,b):
        return (all(x>=y for x,y in zip(a.conditional_gain,b.conditional_gain)) and
                all(x<=y for x,y in zip(a.burden,b.burden)) and
                (a.conditional_gain!=b.conditional_gain or a.burden!=b.burden))
    return evaluations, tuple(e.id for e in candidates if not any(dominates(f,e) for f in candidates))


def fixture():
    # Same receipts, four possible explanations; not legal conclusions.
    worlds=tuple(World(k,(v,t)) for k,v,t in [('A','base','current'),('B','variable','current'),('C','deduction','current'),('D','payment','delayed')])
    def q(id,answers,controller='self',access='available',safety='clear',burden=(1,0,0)):
        return Question(id,tuple(zip('ABCD',((a,) if isinstance(a,str) else a for a in answers))),controller,access,safety,burden)
    questions=(q('contract',['changed','same','same','same']),q('payment_period',['current','current','current','delayed'],burden=(2,0,0)),
        q('payslip',['base','variable','deduction','payment'],access='uncertain',burden=(3,0,1)),
        q('employer_ledger',['base','variable','deduction','payment'],controller='employer',safety='unknown'),
        q('repeat_receipts',['same']*4),q('coworker_private_pay',['A','B','C','D'],controller='other',safety='unsafe'))
    return worlds,questions
