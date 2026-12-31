"""Contract tests with deliberately synthetic replies, never a runtime acceptance receipt."""
import json
import unittest
from copy import deepcopy

from agent_review import review, StopReview, FOLDER


def fixture(name):
    return json.loads((FOLDER/(name+'.json')).read_bytes())


class TestClient:
    """Serve only the shapes touched by the example and track all outgoing arguments."""
    def __init__(self,fault=None):
        self.fault=fault
        self.calls=[]
        self.baseline_count=0

    def __call__(self,name,args):
        self.calls.append((name,deepcopy(args)))
        if name=='utm_snapshot':
            if args: raise AssertionError('Snapshot takes no parameters')
            c=fixture('catalog')
            if self.fault=='catalog' or (self.fault=='late-edit' and self.baseline_count>=2):
                c['entitlements'][0]['priceVBucks']=650
            return c
        if name!='utm_lab':raise AssertionError('Unexpected tool '+name)
        r={'format':'utm.lab.1','environment':'local-simulation','realTransactions':False,'projectWrites':False}
        what=args['action']
        if what in ('matrix','simulate'):
            actor=args['scenario']
            held=actor['inventory']=={'expedition_pass':1}
            expected=fixture('owner' if held else 'new-player')
            if what=='matrix':
                expected={k:v for k,v in expected.items() if k in ['age','country','platform','inventory']}
            if actor!=expected:raise AssertionError('Player changed')
            shared={'granted':0 if held else 1,'reasons':['already_owned'] if held else [],
                    'state':'blocked' if held else 'completed'}
            if what=='simulate':
                r.update(shared,id='expedition_pass',outcome='success',before=actor['inventory'],
                         after={'expedition_pass':1},buyOfferResult=None if held else True,
                         simulatedVBucks=0 if held else 750)
                if held and self.fault=='owner-spend':r['simulatedVBucks']=750
            else:
                r['cases']=[dict(shared,offerId=k,case='success',exercised=not held,checkMatched=True)
                            for k in ('weekend','expedition_pass')]
                if self.fault=='alternate':r['cases'][0]['reasons']=['country_blocked']
        elif what=='record_matrix':
            if args!=dict(fixture('selection'),action=what):raise AssertionError('Wrong selection')
            suite=[]
            for i,(key,mode,price,cost,count) in enumerate([
                ('expedition_pass','cancel',750,0,0),('expedition_pass','success',750,750,1),
                ('prism_shards','duplicate',800,800,1)]):
                s=dict(offerId=key,delivery='direct',outcome=mode,age=18,country='CA',platform='Windows')
                if i==2:s['prices']={'prism_shards':800}
                suite.append(dict(label='test '+str(i),scenario=s,expected=dict(price=price,simulatedVBucks=cost,granted=count)))
            r.update(recorded=3,suite=dict(format='utm.lab.checks.1',checks=suite))
            self.recording=deepcopy(r['suite'])
            if self.fault=='wrong-price':suite[2]['expected']['price']=250
        elif what=='record':
            if args.get('scenario')!=fixture('owner'):raise AssertionError('Wrong explicit ownership scenario')
            obs=dict(available=False,state='blocked',reasons=['already_owned'],price=750,buyOfferResult=None,
                     inventory={'expedition_pass':1},simulatedVBucks=0,granted=0)
            if self.fault=='owner-prompt':obs['buyOfferResult']=False
            if self.fault=='owner-limit':obs['inventory']['expedition_pass']=2
            r['suite']=dict(format='utm.lab.checks.1',checks=[dict(scenario=args['scenario'],label='owned',expected=obs)])
            self.recording=deepcopy(r['suite'])
        elif what=='check':
            if args.get('suite')!=self.recording:raise AssertionError('Suite rewritten after recording')
            ops=args.get('operations')
            amount=0
            if ops:
                if ops==fixture('preview-plus-50'):amount=800
                elif ops==fixture('pass-700'):amount=700
                else:raise AssertionError('Unexpected operation')
            rows,changes=[],[]
            for i,fields in enumerate([['price'],['price','simulatedVBucks'],[]]):
                diff=[dict(field=f,expected=750,actual=amount) for f in fields] if ops else []
                rows.append(dict(index=i,offerId='prism_shards' if i==2 else 'expedition_pass',
                                 status='changed' if diff else 'matched',differences=diff))
                if diff:
                    changes.append({'index':i,'kind':'introduced','from':'matched','to':'changed',
                        'fields':fields,'values':[dict(field=f,expected=750,current=750,proposed=amount) for f in fields]})
            r.update(total=3,matched=1 if ops else 3,changed=2 if ops else 0,unavailable=0,checks=rows,ok=not ops)
            if len(args['suite']['checks'])==1:
                r.update(total=1,matched=0 if ops else 1,changed=1 if ops else 0,checks=rows[:1])
                if ops:
                    r.update(dryRun=True,projection={'newlyAffected':1,'resolved':0,'transitions':changes[:1],
                              'current':{'matched':1,'changed':0,'unavailable':0}})
                    if self.fault in ('double-grant','eligibility','balance') and amount==700:
                        k={'double-grant':'granted','eligibility':'available','balance':'simulatedVBucks'}[self.fault]
                        rows[0]['differences'].append(dict(field=k,expected=0,actual=1))
                    if self.fault=='stale-owner':r['projection']['current']['matched']=0
                return r
            if ops:
                r.update(dryRun=True,projection={'newlyAffected':2,'resolved':0,'transitions':changes,
                          'current':{'matched':3,'changed':0,'unavailable':0}})
                if self.fault=='changed-order':rows[0],rows[1]=rows[1],rows[0]
                if self.fault=='missing-value':changes[1]['values'].pop()
                if self.fault=='side-effect':r['dryRun']=False
                if self.fault=='cancel-spend':rows[0]['differences'].append(dict(field='simulatedVBucks',expected=0,actual=1))
                if self.fault=='hidden-failure':r['unavailable']=1
                if self.fault=='grant':rows[1]['differences'][1]['field']='granted'
            else:
                self.baseline_count+=1
                if self.fault=='dirty-replay' and self.baseline_count==3:r['matched']=1
        else:raise AssertionError('Unexpected action')
        if self.fault=='revision':r['revision']='different'
        if self.fault=='write':r['projectWrites']=True
        if self.fault=='live':r['realTransactions']=True
        if self.fault=='unknown-environment':del r['environment']
        return r


class RecipeTest(unittest.TestCase):
    def test_only_read_tools(self):
        client=TestClient()
        got=review(client)
        self.assertEqual([got['newPlayerGrant'],got['ownerGrant']],[1,0])
        self.assertEqual(got['proposedPrices'],[800,700])
        self.assertFalse(got['applied'])
        self.assertEqual(got['ownerPreview'],{'listingPrices':[800,700],'inventory':{'expedition_pass':1},
                          'granted':0,'simulatedVBucks':0,'available':False})
        self.assertEqual(client.baseline_count,3)
        self.assertEqual([c.get('action','snapshot') for _,c in client.calls],
            ['snapshot','simulate','matrix','simulate','matrix','record_matrix','check','check',
             'check','snapshot','check','check','snapshot','record','check','check','check','snapshot',
             'check','check','snapshot'])

    def test_two_alternatives(self):
        a=fixture('preview-plus-50')
        self.assertEqual(len({e['id'] for e in a}),9)
        self.assertEqual(next(o for o in a if o['id']=='weekend'),
            {'id':'weekend','op':'update','group':'alternateOffers','parentId':'expedition_pass','value':{'priceVBucks':600}})
        self.assertEqual(fixture('pass-700'),
            [{'op':'update','group':'entitlements','id':'expedition_pass','value':{'priceVBucks':700}}])

    def test_held_is_only_difference(self):
        new,owner=fixture('new-player'),fixture('owner')
        self.assertEqual(new.pop('inventory'),{})
        self.assertEqual(owner.pop('inventory'),{'expedition_pass':1})
        self.assertEqual(new,owner)


def reject(fault):
    def test(self):
        with self.assertRaises(StopReview):
            review(TestClient(fault))
    return test


for bad in ('catalog','late-edit','alternate','write','live','revision','unknown-environment','owner-spend',
            'wrong-price','changed-order','missing-value','side-effect','cancel-spend','grant','hidden-failure','dirty-replay',
            'owner-prompt','owner-limit','double-grant','eligibility','balance','stale-owner'):
    setattr(RecipeTest,'test_reject_'+bad.replace('-','_'), reject(bad))

if __name__=='__main__':
    unittest.main()
