"""A read-only Summit Isles recipe for an existing UTM stdio client.

Supply an adapter call(tool_name, arguments) that returns the decoded tool result.
This module never creates a process, writes a catalog, stores a token, or contacts a service.
"""
from __future__ import annotations
import copy
import json
import hashlib
from pathlib import Path

FOLDER=Path(__file__).resolve().parent
PIN='af42319e929b3116a976fb23d07ed25493f431119cf9e34aa382b110591a0b08'
PASS='expedition_pass'
SHARDS='prism_shards'
WHO={'age':18,'country':'CA','platform':'Windows'}
CELLS=[{'offerId':PASS,'case':'cancel'}, {'offerId':PASS,'case':'success'},
       {'offerId':SHARDS,'case':'duplicate'}]


class StopReview(ValueError):
    """Do not describe a difference as safe or update a baseline after any refusal."""


def verify(cond,msg):
    if not cond:
        raise StopReview(msg)


def inputs():
    raw=(FOLDER/'catalog.json').read_bytes()
    verify(hashlib.sha256(raw).hexdigest()==PIN,'This example requires the original synthetic catalog.')
    example=json.loads(raw)
    def actor(n):
        return dict(WHO,inventory={PASS:n} if n else {},delivery='direct',outcome='success',offerId=PASS)
    def price(group,offer,value,**extra):
        return dict(op='update',group=group,id=offer,value={'priceVBucks':value},**extra)
    batch=[]
    for row in example['entitlements']:
        batch.append(price('entitlements',row['id'],row['priceVBucks']+50))
        for alt in row['alternateOffers']:
            batch.append(price('alternateOffers',alt['id'],alt['priceVBucks']+50,parentId=row['id']))
    for row in example['bundles']:
        batch.append(price('bundles',row['id'],row['priceVBucks']+50))
    return {'new-player':actor(0),'owner':actor(1),
            'selection':dict(scenario=dict(WHO,prices={SHARDS:800}),cases=copy.deepcopy(CELLS)),
            'preview-plus-50':batch,'pass-700':[price('entitlements',PASS,700)]}


def checked_projection(report,after):
    """Reject even a numerically plausible comparison on the wrong check or field."""
    verify(report.get('dryRun') is True and report.get('ok') is False,'Missing proposal status.')
    verify([report.get(k) for k in ('total','matched','changed','unavailable')]==[3,1,2,0],
           'Expected exactly two changes, one match and no unavailable check.')
    transition=report.get('projection',{})
    verify(transition.get('current')=={'matched':3,'changed':0,'unavailable':0} and
           transition.get('newlyAffected')==2 and transition.get('resolved')==0,
           'Checks were already different or this proposal no longer matches the review.')
    delta=transition.get('transitions',[])
    rows=report.get('checks',[])
    verify(len(delta)==2 and len(rows)==3,'Incomplete comparison.')
    for i,want in enumerate((['price'],['price','simulatedVBucks'],[])):
        row=rows[i]
        verify(row.get('index')==i and row.get('offerId')==CELLS[i]['offerId']
               and row.get('status')==('changed' if want else 'matched'), 'Results out of order.')
        verify(row.get('differences')==[dict(field=f,expected=750,actual=after) for f in want],
               'Unexpected listing, inventory, timing or simulated spend change.')
        if want:
            step=delta[i]
            verify(step.get('index')==i and step.get('kind')=='introduced'
                   and step.get('from')=='matched' and step.get('to')=='changed'
                   and step.get('fields')==want and step.get('values')==[
                       dict(field=f,expected=750,current=750,proposed=after) for f in want],
                   'Proposal does not line up with the saved observations.')


def owner_guard(lab,data,snapshot):
    """Proposed owner check, intentionally separate from the three captured desktop results."""
    one=lab('record',scenario=data['owner'])
    suite=one.get('suite',{})
    checks=suite.get('checks',[])
    verify(suite.get('format')=='utm.lab.checks.1' and len(checks)==1 and
           checks[0].get('scenario')==data['owner'],'Owner fixture changed while recording.')
    observed=checks[0]['expected']
    must_hold={'available':False,'state':'blocked','reasons':['already_owned'],'price':750,
               'inventory':{PASS:1},'simulatedVBucks':0,'granted':0,'buyOfferResult':None}
    verify(all(k in observed and type(observed[k]) is type(v) and observed[k]==v for k,v in must_hold.items()),
           'An owner must retain one pass without another prompt, grant or spend.')
    clean=lab('check',suite=suite)
    verify(clean.get('ok') is True and clean.get('total')==clean.get('matched')==1
           and clean.get('changed')==clean.get('unavailable')==0,'Owner baseline changed.')
    prices=[]
    for name,price in [('preview-plus-50',800),('pass-700',700)]:
        result=lab('check',suite=suite,operations=data[name])
        rows=result.get('checks',[])
        verify(result.get('dryRun') is True and result.get('ok') is False and
               (result.get('total'),result.get('matched'),result.get('changed'),result.get('unavailable'))==(1,0,1,0)
               and len(rows)==1 and rows[0].get('offerId')==PASS and rows[0].get('index')==0
               and rows[0].get('status')=='changed' and rows[0].get('differences')==[
                   dict(field='price',expected=750,actual=price)],
               'Owner preview changed more than the listing price.')
        projection=result.get('projection',{})
        verify(projection.get('current')==dict(matched=1,changed=0,unavailable=0) and
               projection.get('newlyAffected')==1 and projection.get('resolved')==0 and
               projection.get('transitions')==[{'index':0,'kind':'introduced','from':'matched','to':'changed',
                    'fields':['price'],'values':[dict(field='price',expected=750,current=750,proposed=price)]}],
               'Owner preview does not match its original observation.')
        prices.append(rows[0]['differences'][0]['actual'])
        verify(lab('check',suite=suite)==clean,'Owner baseline changed after preview.')
        snapshot()
    return {'listingPrices':prices,'inventory':observed['inventory'],'granted':observed['granted'],
            'simulatedVBucks':observed['simulatedVBucks'],'available':observed['available']}


def review(call):
    """Use only utm_snapshot and utm_lab. No write-capable tool or export directory is needed."""
    data=inputs()
    expected=json.loads((FOLDER/'catalog.json').read_bytes())
    def snapshot():
        verify(call('utm_snapshot',{})==expected,'The stdio client is not reading the supplied catalog.')
    def lab(action,**args):
        result=call('utm_lab',copy.deepcopy(dict(action=action,**args)))
        verify(isinstance(result,dict) and result.get('format')=='utm.lab.1'
               and result.get('environment')=='local-simulation' and result.get('realTransactions') is False
               and result.get('projectWrites') is False and 'revision' not in result,
               'Expected a read-only, local stdio result.')
        return copy.deepcopy(result)
    snapshot()
    grants=[]
    for n,name in enumerate(('new-player','owner')):
        s=data[name]
        trace=lab('simulate',scenario=s)
        verify(trace.get('id')==PASS and trace.get('outcome')=='success'
               and trace.get('before')==s['inventory'] and trace.get('after')=={PASS:1}
               and trace.get('state')==('blocked' if n else 'completed')
               and trace.get('reasons')==(['already_owned'] if n else [])
               and trace.get('buyOfferResult') is (None if n else True) and 'buyOfferResult' in trace
               and trace.get('granted')==1-n and trace.get('simulatedVBucks')==(0 if n else 750),
               'The reported starting inventory or simulated grant differs.')
        grants.append(trace['granted'])
        grid=lab('matrix',scenario=dict(WHO,inventory=s['inventory']))
        for offer in (PASS,'weekend'):
            cells=[c for c in grid['cases'] if c['offerId']==offer and c['case']=='success']
            verify(len(cells)==1 and cells[0]['exercised'] is (not n)
                   and cells[0]['checkMatched'] is True and cells[0]['granted']==1-n
                   and cells[0]['state']==trace['state'] and cells[0]['reasons']==trace['reasons'],
                   'The two offers do not share this ownership behavior.')
    saved=lab('record_matrix',**data['selection'])
    suite=saved.get('suite',{})
    verify(saved.get('recorded')==3 and suite.get('format')=='utm.lab.checks.1'
           and len(suite.get('checks',[]))==3,'Save all three checks against one example.')
    for i,c in enumerate(suite['checks']):
        s=c['scenario']
        verify(s['offerId']==CELLS[i]['offerId'] and s['outcome']==CELLS[i]['case']
               and s['delivery']=='direct' and all(s.get(k)==v for k,v in WHO.items())
               and not s.get('inventory') and (i!=2 or s.get('prices')=={SHARDS:800}),
               'A recorded player or outcome changed.')
        obs=c['expected']
        verify((obs['price'],obs['simulatedVBucks'],obs['granted'])==[(750,0,0),(750,750,1),(800,800,1)][i],
               'The reference price, spend or granted quantity differs.')
    first=lab('check',suite=suite)
    verify(first.get('ok') is True and first.get('matched')==first.get('total')==3
           and first.get('changed')==first.get('unavailable')==0,'Review needs a clean baseline.')
    reviewed=[]
    for name,amount in [('preview-plus-50',800),('pass-700',700)]:
        proposal=lab('check',suite=suite,operations=data[name])
        checked_projection(proposal,amount)
        reviewed.append(proposal['checks'][0]['differences'][0]['actual'])
        verify(lab('check',suite=suite)==first,'The saved results changed during preview.')
        snapshot()
    # An agent should present these as two alternatives, never a sequence of applied edits.
    owner=owner_guard(lab,data,snapshot)
    differences=proposal['projection']['transitions']
    return {'environment':first['environment'],'offer':PASS,'initial':suite['checks'][0]['expected']['price'],
            'newPlayerGrant':grants[0],'ownerGrant':grants[1],'alternateAlsoBlocked':'weekend','ownerPreview':owner,
            'proposedPrices':reviewed,'firstPurchase':differences[1]['fields'],'cancellation':differences[0]['fields'],
            'unchangedCheck':'prism_shards / duplicate at 800','baselineMatches':first['matched'],
            'projectWrites':first['projectWrites'],'realTransactions':first['realTransactions'],'applied':False}


if __name__=='__main__':
    # Print only the inputs. Results must come from the connected read-only adapter.
    print(json.dumps(inputs(),indent=2))
