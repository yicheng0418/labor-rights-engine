"""Synthetic exact integer allocation; no legal entitlement or identity inference."""
from collections import deque
from dataclasses import dataclass

@dataclass(frozen=True)
class Payment:
    id: str
    payer: str
    recipient: str
    fen: int
    # (bucket id, lower, upper); include explicit unknown bucket if possible.
    edges: tuple[tuple[str, int, int], ...]

@dataclass(frozen=True)
class Bucket:
    id: str
    recipient: str
    lower: int = 0
    upper: int | None = None


def solve(payments, buckets, *, scope_confirmed):
    """Returns exact marginal bounds, or None for contradictory constraints.
    Scope confirmation is a synthetic host assertion, not evidence verification.
    Unknown upper bound on allocated cash is bounded by observed cash, not debt.
    """
    if scope_confirmed is not True:
        raise ValueError('scope not confirmed')
    payments, buckets = tuple(payments), tuple(buckets)
    def nat(x): return type(x) is int and x >= 0
    def name(x): return isinstance(x, str) and bool(x.strip())
    if len(payments)>128 or len(buckets)>128 or sum(len(p.edges) for p in payments)>1024:
        raise ValueError('prototype capacity exceeded')
    if len({p.id for p in payments}) != len(payments) or len({b.id for b in buckets}) != len(buckets):
        raise ValueError('duplicate id')
    bm = {b.id:b for b in buckets}
    total = sum(p.fen for p in payments if nat(p.fen))
    if total > 10**15: raise ValueError('prototype amount limit')
    arcs = []
    s,t = ('s',),('t',)
    for b in buckets:
        if not name(b.id) or not name(b.recipient) or not nat(b.lower) or (b.upper is not None and (not nat(b.upper) or b.upper < b.lower)):
            raise ValueError('invalid bucket')
        arcs.append((('b',b.id),t,b.lower,total if b.upper is None else b.upper))
    for p in payments:
        if not all(map(name,(p.id,p.payer,p.recipient))) or p.payer==p.recipient or not nat(p.fen) or len({e[0] for e in p.edges})!=len(p.edges):
            raise ValueError('invalid payment')
        arcs.append((s,('p',p.id),p.fen,p.fen))
        for bid,lo,hi in p.edges:
            if bid not in bm or bm[bid].recipient!=p.recipient or not nat(lo) or not nat(hi) or not lo<=hi<=p.fen:
                raise ValueError('invalid allocation edge')
            arcs.append((('p',p.id),('b',bid),lo,hi))
    arcs.append((t,s,total,total))
    def feasible(override=None):
        graph={}; balance={}; ss,tt=('ss',),('tt',)
        def add(u,v,c):
            graph.setdefault(u,{}); graph.setdefault(v,{})
            graph[u][v]=graph[u].get(v,0)+c; graph[v].setdefault(u,0)
        for i,(u,v,lo,hi) in enumerate(arcs):
            if override is not None and i==override[0]: lo,hi=override[1:]
            if lo>hi: return False
            add(u,v,hi-lo); balance[u]=balance.get(u,0)-lo; balance[v]=balance.get(v,0)+lo
        need=0
        for v,d in balance.items():
            if d>0: add(ss,v,d); need+=d
            elif d<0: add(v,tt,-d)
        while need:
            prev={ss:None}; q=deque([ss])
            while q and tt not in prev:
                u=q.popleft()
                for v,c in graph[u].items():
                    if c>0 and v not in prev: prev[v]=u; q.append(v)
            if tt not in prev: return False
            v=tt; amount=need
            while v!=ss: u=prev[v]; amount=min(amount,graph[u][v]); v=u
            v=tt
            while v!=ss: u=prev[v]; graph[u][v]-=amount; graph[v][u]+=amount; v=u
            need-=amount
        return True
    if not feasible(): return None
    result={}
    for i,b in enumerate(buckets):
        _,_,lo,hi=arcs[i]; hi=min(hi,total)
        l,h=lo,hi
        while l<h:
            mid=(l+h)//2
            if feasible((i,lo,mid)): h=mid
            else: l=mid+1
        minimum=l; l,h=minimum,hi
        while l<h:
            mid=(l+h+1)//2
            if feasible((i,mid,hi)): l=mid
            else: h=mid-1
        result[b.id]=(minimum,l)
    return result
