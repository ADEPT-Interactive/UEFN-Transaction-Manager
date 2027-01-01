"""Read inert, disposable observations only. No installer, process observer or real GUI."""
from contextlib import redirect_stderr
import io
import json
from pathlib import Path
import tempfile
import unittest

import candidate as c
import manual as m
import manual_check as check
import phase_review as verify
import test_agent_check
import test_manual
import test_windows_manual
import windows_manual as win


class Collected(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        from source_snapshot import collect
        cls.src = collect()

    def setUp(self):
        td = self.enterContext(tempfile.TemporaryDirectory())
        self.root = Path(td).resolve()
        self.enterContext(redirect_stderr(io.StringIO()))

    def fixture(self,windows):
        host = 'x86_64-pc-windows-msvc' if windows else 'x86_64-unknown-linux-gnu'
        args = test_manual.Manual.data(self,host)
        a,b = self.root/'a',self.root/'b'
        receipt,outputs = m.prepare(*args)
        pin = c.sha(outputs['review.json'])
        for tree in (a,b):
            tree.mkdir()
            for name,raw in outputs.items():
                (tree/name).write_bytes(raw)
        record = check.compare(a,b,pin,*args[:3])
        native = receipt['native']
        def row(phase,data,directory=None):
            folder = directory or check.observations(phase,receipt['sha256'],self.root)
            report = (win.desktop_result(phase,receipt,pin,args[0],data) if windows and phase!='cli' else
                      check.phase_result(phase,receipt,pin,data))
            return check.write_phase(folder,report),folder
        recipe = check.recipe(self.src,'powershell' if windows else 'sh')
        example = dict(catalog=c.sha(self.src[m.SAMPLE+'catalog.json']),guideSha256=c.sha(recipe.encode()),
                       firstGrant=1,firstSpend=750,ownerReason='already_owned',ownerGrant=0,ownerSpend=0,
                       matched=3,newlyAffected=2,unaffected=1,projectWrites=False,realTransactions=False)
        update = dict(manifest=native['manifestSha256'],files=native['files'],bytes=native['unpackedBytes'],
                      projectWrites=False,verified=True,signatureVerified=False,reused=True,selected=True,
                      damagedValid=False,rollbackSequence=2,emptyAfterRollback=True)
        cli = row('cli',dict(example=example,agent=True,catalogReview=True,updates=update,
                             stdioSdk='1.32.1' if windows else None,userMenuTest=not windows))
        return row,record,cli,outputs[receipt['name']]

    def test_windows_and_rejection(self):
        row,record,cli,_ = self.fixture(True)
        records = [cli]
        for phase in win.CASES:
            result = dict(case=phase,sdk='1.32.1',revoked=True)
            if phase=='absent':
                result.update(mutationRefused=True)
            else:
                result.update(revisionSha256=c.sha(phase.encode()),price=750)
                if phase=='migration':
                    result.update(identities=10,retired=6)
                elif phase!='first':
                    result.update(price=650,recorded=12,replayed=12,customTarget=phase=='custom')
            records.append(row(phase,result))
        samples = test_windows_manual.samples()
        legacy = verify.downloads.existing_clients()['portable']
        result = dict(samples=samples,medians=verify.summarize(samples),
                      observer=c.sha(self.src['next/studio/benchmark-ready.ps1']),
                      runner=c.sha(self.src['next/studio/benchmark.py']),fixture=c.sha(self.src['next/tests/static.fixture']),
                      legacy=dict(sha256=legacy['sha256'],archiveBytes=legacy['bytes'],unpackedBytes=300000000,
                                  originalMain='0'*64,isolatedMain='1'*64))
        records.append(row('measure',result))
        def collect(rows):
            return verify.collect(record,self.src,rows)
        self.assertEqual(collect(records)['missing'],[])
        self.assertEqual(collect(records[:-1])['missing'],['measure'])
        self.assertEqual(collect(records)['phases']['measure']['launches'],12)
        self.assertFalse(collect(records)['publicationAuthorized'])
        for rows in [records+[cli],[('f'*64,cli[1])]]:
            with self.assertRaises(ValueError):
                collect(rows)
        result['medians']['legacy-fresh']['catalogMs']=50
        with self.assertRaisesRegex(ValueError,'Medians'):
            collect([row('measure',result)])
        original = (cli[1]/'phase.json').read_bytes()
        for field in ('review','archive','source','driver','original','nativeManifest','native'):
            report = c.parse(original)
            report[field] = '0'*64
            body = json.dumps(report).encode()
            (cli[1]/'phase.json').write_bytes(body)
            with self.subTest(field=field),self.assertRaisesRegex(ValueError,'Different package'):
                collect([(c.sha(body),cli[1])])

    def test_linux_measurements_and_mixed_captures(self):
        row,record,cli,raw = self.fixture(False)
        layout = c.entries(raw,False,prefix=m.LINUX_NAME+'/',executable=m.delivery.EXEC)
        records = [cli]
        for phase in ('x11','wayland','measure'):
            area = check.observations(phase,record['identical'][record['name']],self.root)
            if phase=='wayland':
                (area/'weston.log').write_bytes(b'private fixture')
                data = dict(weston=True,accessibleOffers=True,accessibleStorePreview=True,
                            westonLogSha256=c.sha(b'private fixture'))
            else:
                if phase=='measure':
                    names = ('example-1.png','example-2.png','example-3.png')
                    body = json.dumps(test_manual.Manual.linux_samples(layout)).encode()
                    (area/'metrics.json').write_bytes(body)
                    data = check.metric_summary(body,layout)
                else:
                    names = ('menu.png','menu-shortcuts.png')
                    data = dict(repaired=True,statePreserved=True,menuId=m.LINUX_ID)
                for name in names:
                    (area/name).write_bytes(b'\x89PNG\r\n\x1a\n'+name.encode())
                data['captures'] = verify.frames(area,names)
            records.append(row(phase,data,area))
        result = verify.collect(record,self.src,records,layout)
        self.assertEqual(result['missing'],['agent-x11'])
        agent = check.observations('agent-x11',record['identical'][record['name']],self.root)
        test_agent_check.agent_observations(agent)
        records.append(row('agent-x11',check.agent_result(agent,self.src),agent))
        result = verify.collect(record,self.src,records,layout)
        self.assertEqual(result['missing'],[])
        self.assertNotIn('revisionSha256',json.dumps(result))
        self.assertIsNone(result['phases']['cli']['stdioSdk'])
        self.assertNotIn('private fixture',json.dumps(result))
        self.assertEqual(result['phases']['measure']['freshProfiles'],3)
        (records[1][1]/'menu.png').write_bytes(b'\x89PNG\r\n\x1a\nother')
        with self.assertRaisesRegex(ValueError,'Mismatch'):
            verify.collect(record,self.src,records,layout)
