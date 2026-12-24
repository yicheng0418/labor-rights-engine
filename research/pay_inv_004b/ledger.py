"""Synthetic integer difference constraints; no legal or identity inference."""
from dataclasses import dataclass

@dataclass(frozen=True)
class Key:
    worker: str
    entity: str
    period: str
    currency: str
    metric: str
    basis: str
    region: str

@dataclass(frozen=True)
class Fact:
    id: str
    key: Key
    lo: int
    hi: int | None
    status: str = 'reviewed'

@dataclass(frozen=True)
class Link:
    id: str
    left: Key
    right: Key
    lo: int
    hi: int
    supports: tuple[str, ...]
    reviewed: bool = False


def reconcile(keys, facts, links=(), *, withdrawn=()):
    """Conditional projections; each connected conflicting component abstains.
    Links mean lo <= left-right <= hi, and need active reviewed supports.
    All IDs and scopes are synthetic assertions, not authentication.
    """
    keys, facts, links = tuple(keys), tuple(facts), tuple(links)
    ids = [f.id for f in facts]+[l.id for l in links]
    if len(keys)>64 or len(ids)>512 or len(set(keys))!=len(keys) or len(set(ids))!=len(ids) or any(not isinstance(i,str) or not i.strip() for i in ids):
        raise ValueError('invalid ID or capacity')
    for k in keys:
        if any(not isinstance(v,str) or not v.strip() for v in vars(k).values()): raise ValueError('invalid scope')
    def integer(v): return type(v) is int and abs(v)<=10**15
    fm={f.id:f for f in facts}; active=set(ids)-set(withdrawn)
    if not set(withdrawn)<=set(ids): raise ValueError('unknown withdrawal')
    for f in facts:
        if f.key not in keys or f.status not in ('reviewed','reported','disputed') or not integer(f.lo) or f.lo<0 or (f.hi is not None and (not integer(f.hi) or f.hi<f.lo)): raise ValueError('invalid fact')
    enabled=[]; blocked=[]
    def scope(k): return (k.worker,k.entity,k.period,k.currency,k.region)
    for l in links:
        if l.left not in keys or l.right not in keys or l.left==l.right or not integer(l.lo) or not integer(l.hi) or l.lo>l.hi or type(l.reviewed) is not bool or not l.supports or len(set(l.supports))!=len(l.supports) or not set(l.supports)<=set(fm): raise ValueError('invalid link')
        if scope(l.left)!=scope(l.right): raise ValueError('cross scope link unsupported')
        if l.id in active and l.reviewed and all(i in active and fm[i].status=='reviewed' and scope(fm[i].key)==scope(l.left) for i in l.supports): enabled.append(l)
        else: blocked.append(l.id)
    # Dependency connectivity includes support keys, even without numeric edges.
    groups=[{l.left,l.right,*(fm[i].key for i in l.supports)} for l in enabled]
    result={}; remaining=set(keys)
    while remaining:
        component={next(iter(remaining))}
        while True:
            new=component|{k for g in groups if component & g for k in g}
            if new==component: break
            component=new
        remaining-=component
        ks=[k for k in keys if k in component]; ix={k:i+1 for i,k in enumerate(ks)}; n=len(ks)+1
        d=[[None]*n for _ in range(n)]
        for i in range(n): d[i][i]=0
        def edge(u,v,w):
            if d[u][v] is None or w<d[u][v]: d[u][v]=w
        support=[]
        for k in ks: edge(ix[k],0,0) # nonnegative
        for f in facts:
            if f.key not in component or f.id not in active or f.status!='reviewed': continue
            support.append(f.id); edge(ix[f.key],0,-f.lo)
            if f.hi is not None: edge(0,ix[f.key],f.hi)
        for l in enabled:
            if l.left not in component: continue
            support.extend((l.id,*l.supports)); edge(ix[l.right],ix[l.left],l.hi); edge(ix[l.left],ix[l.right],-l.lo)
        for m in range(n):
            for i in range(n):
                if d[i][m] is None: continue
                for j in range(n):
                    if d[m][j] is not None: edge(i,j,d[i][m]+d[m][j])
        conflict=any(d[i][i]<0 for i in range(n))
        for k in ks:
            i=ix[k]; result[k]={'state':'conflict' if conflict else 'conditional_range','range':None if conflict else (-d[i][0],d[0][i]),'component_support':tuple(sorted(set(support)))}
    return result,tuple(sorted(blocked))
