"""Exercise the current delivery code on inert files. No packaged program is launched."""
from copy import deepcopy
import json
import re
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import candidate as c
import check_dispatch
import downloads
import manual as m
import manual_check as check
from test_candidate import sample, fixture_credits


class Manual(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        from source_snapshot import collect
        cls.src = collect()

    def data(self, target):
        doc, files = sample(self.src, target)
        doc['compiler'] = 'fixture toolchain'
        doc['sha256'] = 'c' * 64
        proof = dict(format='utm.private.delivery-readback.1', source=c.PIN['sha256'], target=target,
                     archiveSha256=doc['sha256'], publication=False)
        return doc, files, self.src, proof

    def test_six_available_sources_survive_docs(self):
        text = m.example(self.src).decode()
        self.assertNotIn('{{', text)
        examples = re.findall(r'### ([-a-z0-9]+\.json)\n\n\x60{3}json\n(.*?)\n\x60{3}', text, re.S)
        self.assertEqual([k for k, _ in examples], [k + '.json' for k in m.EXAMPLES])
        for name, body in examples:
            self.assertEqual(body.encode(), self.src[m.SAMPLE + name].rstrip(b'\n'))
        self.assertEqual(text.count('check catalog.json checks.json --patch pass-700.json --fail-on-change'), 2)

    def test_ci_compares_source_content_independently_of_compression(self):
        # An inert archive identity is sufficient for this content-only check.
        raw = c.descriptor(self.src, 'd'*40, 'e'*64, 123, c.checksums(self.src))
        pin = c.sha(raw)
        matched = check_dispatch.match(self.src,raw,pin)
        self.assertEqual(matched['entries'],len(self.src))
        self.assertEqual(len(matched['locks']),4)
        with self.assertRaisesRegex(ValueError,'approved'):
            check_dispatch.match(self.src,raw,'0'*64)
        names = ['next/Cargo.lock','next/MIGRATION.md','next/studio/src/acceptance.js',
                 '.github/workflows/utm5-offline.yml','scripts/utm5-release/check_dispatch.py']
        for name in names:
            with self.subTest(name=name), self.assertRaisesRegex(ValueError,'manifest'):
                check_dispatch.match({**self.src,name:self.src[name]+b'x'},raw,pin)
        for field, value in [('entries',1), ('inputs',1), ('version','4.6.1'), ('locks',{})]:
            bad = (json.dumps({**matched,field:value},indent=2)+'\n').encode()
            with self.subTest(field=field), self.assertRaisesRegex(ValueError,'Incorrect'):
                check_dispatch.match(self.src,bad,c.sha(bad))

    def test_source_kit_carries_guest_observer_without_git_history(self):
        required={'scripts/utm5-release/'+p for p in ('candidate.py','registered.py','registered_checks.py',
                  'private_delivery.py','guest-state.ps1')}
        required.update('next/bridge/'+p for p in ('assemble.py','legacy_channel.py','provenance.py'))
        required.update('next/tests/'+p for p in ('legacy_sources.py','dynamic.fixture','legacy-preset.json',
                                                 'legacy-preset.fixture'))
        self.assertLessEqual(required,set(self.src))
        self.assertFalse(any('.git' in name.split('/') or name.endswith(('.exe','.bundle','.dpapi'))
                             for name in self.src))
        self.assertNotIn('scripts/utm5-release/candidate.json',self.src)

    def test_reject_unpinned_delivery_tools_and_newer_instructions(self):
        doc, files, src, proof = self.data('x86_64-unknown-linux-gnu')
        for name in (*[m.TEMPLATES + name for name in m.GUIDES], 'scripts/utm5-release/manual.py'):
            old = dict(src)
            del old[name]
            for edited in (old, {**old, name:src[name] + b'\n'}):
                with self.subTest(name=name), self.assertRaisesRegex(ValueError, 'pinned'):
                    m.prepare(doc, files, edited, proof)
        install = 'next/studio/distribution/user-install.py'
        with self.assertRaisesRegex(ValueError, 'repair workflow'):
            m.linux_layout(files, {**src, install:src[install].replace(b'def repair():', b'def obsolete():')})

    def test_windows_native_members_and_simulation(self):
        args = self.data('x86_64-pc-windows-msvc')
        receipt, outputs = m.prepare(*args)
        self.assertFalse(receipt['publishable'] or receipt['installed'] or receipt['stableUpdater'])
        self.assertEqual(receipt['name'], 'UEFN-Transaction-Manager-5.0.0-Windows-x64.zip')
        files = c.entries(outputs[receipt['name']], True)
        self.assertEqual(files['utm.exe'], args[1]['utm.exe'])
        self.assertEqual(files['utm-desktop.exe'], args[1]['utm-desktop.exe'])
        self.assertEqual(files['licenses/crates.txt'], args[1]['licenses/crates.txt'])
        self.assertEqual(files['audit/core.lock'], self.src['next/Cargo.lock'])
        self.assertIn(b'Explore Summit Isles', files['README.md'])
        self.assertEqual(c.sha(files['UTM-RELEASE.json']), receipt['native']['manifestSha256'])
        self.assertNotEqual(receipt['native']['manifestSha256'], args[0]['manifestSha256'])
        self.assertNotIn('portable.json', files)
        self.assertEqual(outputs, m.prepare(*args)[1])
        self.assertEqual(c.parse(outputs['review.json']), receipt)
        digest = c.sha(outputs['review.json'])
        only = check.phase_result('verify',receipt,digest,None)
        self.assertFalse(only['execution'])
        self.assertEqual(only['review'],digest)
        self.assertEqual(only['nativeManifest'],receipt['native']['manifestSha256'])
        self.assertIsNone(only['result'])
        for phase, result in (('verify', {'ready':True}), ('cli',None), ('x11',{}), ('unknown',{'a':1})):
            with self.assertRaisesRegex(ValueError,'Missing phase'):
                check.phase_result(phase,receipt,digest,result)

    def test_interrupted_phase_keeps_its_own_directory(self):
        import io
        from contextlib import redirect_stderr
        archive = 'f'*64
        with tempfile.TemporaryDirectory() as tmp, redirect_stderr(io.StringIO()) as log:
            root = Path(tmp)
            first = check.observations('x11',archive,root)
            (first / 'menu.png').write_bytes(b'interrupted')
            fresh = check.observations('x11',archive,root)
            self.assertNotEqual(first,fresh)
            self.assertEqual(list(fresh.iterdir()),[])
            row = dict(phase='x11',archive=archive,result={'fixture':True})
            for unsafe in (dict(phase='cli'),dict(archive='e'*64),dict(phase='verify'),dict(result=None)):
                with self.assertRaises(ValueError):
                    check.write_phase(fresh,dict(row,**unsafe))
            pin = check.write_phase(fresh,row)
            self.assertIn(pin,log.getvalue())
            self.assertEqual(c.sha((fresh/'phase.json').read_bytes()),pin)
            with self.assertRaises(FileExistsError):
                check.write_phase(fresh,dict(row,result={'fixture':False}))
            self.assertEqual(c.parse((fresh/'phase.json').read_bytes()),row)
            self.assertEqual((first/'menu.png').read_bytes(),b'interrupted')
            self.assertFalse((first/'phase.json').exists())
            with self.assertRaises(ValueError):
                check.observations('../escape',archive,root)

    @staticmethod
    def linux_samples(layout):
        from importlib.util import spec_from_file_location, module_from_spec
        spec = spec_from_file_location('metrics_fixture',c.NEXT / 'studio/distribution/process_metrics.py')
        cpu = module_from_spec(spec)
        spec.loader.exec_module(cpu)
        names = ('utm-desktop','WebKitNetworkPr','WebKitWebProces')
        earlier = [dict(pid=i+1,name=n,start_ticks=123,self_ticks=12,waited_ticks=0) for i,n in enumerate(names)]
        later = [dict(r,self_ticks=13,Pss=50,Rss=80) for r in earlier]
        row = dict(window_s=1,nonblank_s=2,sample_s=17,idle_start_s=12,idle_start=earlier,processes=later,
                   pss_kib=150,rss_kib=240,cpu=cpu.cpu_interval(cpu.cpu_sample(earlier,12,100),
                                                             cpu.cpu_sample(later,17,100)))
        trials = [dict(row,trial=i) for i in (1,2,3)]
        keys = ('SHA256SUMS','native/UTM-RELEASE.json','native/utm-desktop','utm-studio')
        return dict(format='utm.linux.metrics.2',package={k:c.sha(layout[k]) for k in keys},
                    trials=trials,median=cpu.summarize(trials))

    def test_linux_metrics_identify_the_measured_wrapper_and_native_pair(self):
        layout = {k:k.encode() for k in ('SHA256SUMS','native/UTM-RELEASE.json','native/utm-desktop','utm-studio')}
        fixture = self.linux_samples(layout)
        body = json.dumps(fixture).encode()
        result = check.metric_summary(body,layout)
        self.assertEqual(result['metricsSha256'],c.sha(body))
        self.assertEqual(result['stableCpuIntervals'],3)
        self.assertEqual(result['median']['idle_cpu_ms'],30)
        self.assertNotIn('pid',json.dumps(result))
        for field in layout:
            with self.assertRaisesRegex(ValueError,'measured package'):
                check.metric_summary(body,{**layout,field:b'substituted'})
        fixture['median']['idle_cpu_ms'] = 0
        with self.assertRaisesRegex(ValueError,'medians'):
            check.metric_summary(json.dumps(fixture).encode(),layout)

    def test_linux_layout_and_permissions(self):
        args = self.data('x86_64-unknown-linux-gnu')
        receipt, outputs = m.prepare(*args)
        self.assertEqual(receipt['name'], 'UEFN-Transaction-Manager-5.0.0-Linux-x86_64.tar.xz')
        native = c.entries(outputs[receipt['native']['name']], False)
        self.assertEqual(native['utm-desktop'], args[1]['utm-desktop'])
        self.assertEqual(native['utm'], args[1]['utm'])
        outer = m.linux_layout(native, self.src)
        m.check_linux(outputs[receipt['name']], outer)
        compile(outer['user-install.py'], 'user-install.py', 'exec')
        self.assertIn(b'NAME = "utm-studio-5"', outer['user-install.py'])
        self.assertIn(b'Name=UEFN Transaction Manager 5\n', outer['user-install.py'])
        self.assertIn(b'python3 user-install.py repair', outer['README.md'])
        self.assertNotIn(b'private', outer['user-install.py'])
        self.assertIn(receipt['name'].encode(), outer['README.md'])
        self.assertNotIn(b'dev5-private', outer['README.md'])
        self.assertEqual(outer['utm-studio'], self.src['next/studio/distribution/utm-studio'])
        self.assertEqual(outer['SHA256SUMS'], c.checksums({k:v for k,v in outer.items() if k!='SHA256SUMS'}))
        for name in ['user-install.py', 'native/utm-desktop', 'utm.png']:
            with self.subTest(name=name), self.assertRaises(ValueError):
                m.check_linux(outputs[receipt['name']], {**outer, name: b'wrong'})
        self.assertEqual(m.linux_tar(outer), outputs[receipt['name']])

    def test_inconsistent_delivery_refused(self):
        args = self.data('x86_64-pc-windows-msvc')
        for name, value in [('source', '0' * 64), ('target', 'x86_64-pc-windows-gnu'), ('publication', True)]:
            with self.assertRaises(ValueError):
                m.prepare(*args[:3], {**args[3], name:value})
        broken = deepcopy(args[1])
        broken['utm.exe'] = b'changed bytes'
        with self.assertRaisesRegex(ValueError, 'executable'):
            m.prepare(args[0], broken, *args[2:])

    def test_manual_readback_against_independent_pins(self):
        for host in ('x86_64-pc-windows-msvc', 'x86_64-unknown-linux-gnu'):
            with self.subTest(host=host), tempfile.TemporaryDirectory() as d:
                args = self.data(host)
                record, outputs = m.prepare(*args)
                folder = Path(d)
                pin = c.sha(outputs['review.json'])
                for name, raw in outputs.items():
                    (folder / name).write_bytes(raw)
                evidence, files = check.review(folder, pin, *args[:3])
                self.assertEqual(evidence, record)
                self.assertIn('EXAMPLE.md', files)
                with self.assertRaisesRegex(ValueError, 'pin'):
                    check.review(folder, 'c' * 64, *args[:3])
                (folder / record['name']).write_bytes(b'substituted archive')
                with self.assertRaisesRegex(ValueError, 'archive mismatch'):
                    check.review(folder, pin, *args[:3])

    def test_compare_customer_bytes_requires_separate_verified_trees(self):
        self.enterContext(fixture_credits())
        rows = {}
        for host in ('x86_64-pc-windows-gnu', 'x86_64-unknown-linux-gnu'):
            with self.subTest(host=host), tempfile.TemporaryDirectory() as d:
                args = self.data(host)
                one, two = Path(d) / 'A', Path(d) / 'B'
                for folder in (one, two):
                    folder.mkdir()
                    record, outputs = m.prepare(*args)
                    for name, raw in outputs.items():
                        (folder / name).write_bytes(raw)
                pin = c.sha(outputs['review.json'])
                proof = check.compare(one, two, pin, *args[:3])
                self.assertEqual(proof['identical'], record['files'])
                self.assertFalse(proof['publication'])
                kind = 'windows' if 'windows' in host else 'linux'
                raw = json.dumps(proof).encode()
                path = one / proof['name']
                if kind=='windows':
                    with self.assertRaisesRegex(ValueError,'WebView2 loader'):
                        downloads.asset(kind,raw,c.sha(raw),path,self.src)
                    self.enterContext(patch.object(c,'LOADER_PIN',c.sha(args[1]['WebView2Loader.dll'])))
                row = downloads.asset(kind,raw,c.sha(raw),path,self.src)
                self.assertEqual(row['bytes'],path.stat().st_size)
                self.assertEqual(row['manifestSha256'],record['native']['manifestSha256'])
                self.assertEqual(row['extractedBytes'],record['extractedBytes'])
                self.assertTrue(row['url'].endswith('/download/v5.0.0/'+record['name']))
                rows[kind] = row
                # A copy error inside a re-packed archive can survive an archive
                # digest check. Keep counts and expanded sizes exactly the same.
                win = kind=='windows'
                layout = (c.entries(path.read_bytes(), True) if win else
                          c.entries(path.read_bytes(), False, prefix=m.LINUX_NAME+'/', executable=m.delivery.EXEC))
                keys = ['EXAMPLE.md','MIGRATION.md','LICENSE','licenses/rust/MIT.txt','UTM-RELEASE.json']
                keys = keys if win else ['native/'+k for k in keys] + ['user-install.py','utm-studio']
                for key in keys:
                    body = layout[key]
                    changed = {**layout,key:bytes([body[0]^1])+body[1:]}
                    packed = m.pack_archive(changed,True) if win else m.linux_tar(changed)
                    with self.subTest(changed=key), self.assertRaises(ValueError):
                        downloads.readback(packed,proof,win,self.src)
                with self.assertRaisesRegex(ValueError,'comparison digest'):
                    downloads.asset(kind,raw,'0'*64,path,self.src)
                for invalid in (dict(source='0'*64),dict(publication=True),dict(execution=True),
                                dict(nativeManifest='1'*64),dict(entries=proof['entries']+1),
                                dict(format='utm.manual.rebuild.1'),dict(binaries={}),dict(compiler='other'),
                                dict(baseline={**proof['baseline'],'sha256':'1'*64}),
                                dict(baseline={**proof['baseline'],'manifestSha256':'1'*64}),
                                dict(extractedBytes=proof['extractedBytes']+1,unpackedNativeBytes=proof['unpackedNativeBytes']+1),
                                dict(extractedBytes=0),dict(name='UEFN-Transaction-Manager-Installer.exe')):
                    changed = json.dumps({**proof,**invalid}).encode()
                    with self.assertRaises(ValueError):
                        downloads.asset(kind,changed,c.sha(changed),path,self.src)
                if kind=='linux':
                    with self.assertRaisesRegex(ValueError,'two user downloads'):
                        downloads.asset(kind,raw,c.sha(raw),one / record['native']['name'],self.src)
                with self.assertRaisesRegex(ValueError, 'distinct'):
                    check.compare(one, one, pin, *args[:3])
                (two / 'SHA256SUMS').write_bytes(b'tampered')
                with self.assertRaisesRegex(ValueError, 'archive mismatch'):
                    check.compare(one, two, pin, *args[:3])
                (two / 'SHA256SUMS').unlink()
                (two / 'SHA256SUMS').hardlink_to(one / 'SHA256SUMS')
                with self.assertRaisesRegex(ValueError, 'same file'):
                    check.compare(one, two, pin, *args[:3])
                path.write_bytes(b'changed')
                with self.assertRaisesRegex(ValueError,'archive changed'):
                    downloads.asset(kind,raw,c.sha(raw),path,self.src)
        handoff = downloads.review(rows)
        self.assertFalse(any(handoff['metadataChecked'].values()))
        self.assertFalse(handoff['makeLatest'] or handoff['stableUpdate'] or handoff['publicationAuthorized'])
        notes = downloads.notes(handoff)
        self.assertNotRegex(notes,r'/latest|private|target/|/updates/|native\.tar\.xz|utm-source-|libfile_')
        for asset in rows.values():
            for key in ('sha256','manifestSha256','url'):
                self.assertIn(asset[key],notes)
        for old in handoff['legacy'].values():
            self.assertIn(old['url'],notes)
            self.assertIn(old['url'],(c.ROOT/'README.md').read_text('utf8'))
        self._check_remote_contract(handoff)

    def _check_remote_contract(self, handoff):
        def metadata(key):
            tag = downloads.TAGS[key]
            number = 8 if key=='legacy' else 9
            url = f'{downloads.API}/releases/{number}'
            assets = [dict(id=n,url=f'{downloads.API}/releases/assets/{n}',name=row['name'],
                           digest='sha256:'+row['sha256'],size=row['bytes'],state='uploaded',
                           browser_download_url=row['url']) for n,row in enumerate(handoff[key].values(),number*10)]
            return dict(id=number,url=url,assets_url=url+'/assets',tag_name=tag,draft=False,prerelease=False,assets=assets,
                        html_url=downloads.RELEASES+'/tag/'+tag)
        latest = metadata('legacy')
        latest['assets'].append(dict(name='historical-versioned-blockmap'))
        published = metadata('manual')
        commit = '6'*40
        draft = dict(published,draft=True,target_commitish=commit)
        tag = downloads.TAGS['manual']
        target = dict(sha=commit,url=downloads.API+'/git/commits/'+commit,type='commit')
        ref = dict(ref='refs/tags/'+tag,url=downloads.API+'/git/refs/tags/'+tag,object=target)
        head = dict(sha='7'*40,url=downloads.API+'/git/tags/'+'7'*40,type='tag')
        annotated = dict(ref,object=head)
        obj = dict(sha=head['sha'],url=head['url'],tag=tag,object=target)
        rows = handoff['manual']
        proposed = downloads.review(rows,latest,draft=draft,commit=commit)
        self.assertTrue(proposed['metadataChecked']['draft'])
        self.assertEqual(proposed['targetEvidence'],'draft-target')
        live = downloads.review(rows,latest,published=published,commit=commit,ref=ref)
        self.assertTrue(live['metadataChecked']['published'])
        self.assertEqual(live['targetEvidence'],'lightweight-tag')
        self.assertEqual(downloads.review(rows,latest,published=published,commit=commit,ref=annotated,
                                         annotation=obj)['targetEvidence'],'annotated-tag')
        with self.assertRaisesRegex(ValueError,'4.x latest'):
            downloads.review(rows,draft=draft,commit=commit)
        for changes in (dict(commit=None), dict(ref=None), dict(ref=annotated), dict(annotation=obj),
                        dict(ref=dict(ref,url='https://wrong.invalid')),dict(ref=dict(ref,ref='refs/heads/'+tag)),
                        dict(ref=dict(ref,object=dict(target,type='tree'))),dict(commit='0'*40),
                        dict(ref=annotated,annotation=dict(obj,sha='0'*40)),
                        dict(ref=annotated,annotation=dict(obj,tag='v4.6.1')),
                        dict(ref=annotated,annotation=dict(obj,object=dict(target,sha='2'*40)))):
            with self.subTest(rejected=changes), self.assertRaises(ValueError):
                downloads.review(rows,latest,published=published,**{**dict(commit=commit,ref=ref),**changes})
        malformed = [
            ('latest',published),('draft',published),('published',draft),('published',dict(published,prerelease=True)),
            ('draft',dict(draft,url='https://wrong.invalid')),('draft',dict(draft,target_commitish='main')),
            ('draft',dict(draft,assets_url='https://wrong.invalid')),
            ('published',dict(published,assets=published['assets']*2)),
            ('draft',dict(draft,assets=draft['assets']+[dict(name='internal-setup.exe')])),
        ]
        for field,value in [('digest','sha256:'+'a'*64),('size',3),('browser_download_url',rows['linux']['url']),
                            ('state','starter'),('url','https://wrong.invalid'),('id',True)]:
            bad = deepcopy(published)
            bad['assets'][0][field]=value
            malformed.append(('published',bad))
        for phase, data in malformed:
            with self.subTest(phase=phase), self.assertRaises(ValueError):
                if phase=='latest':
                    downloads.review(rows,latest=data)
                else:
                    downloads.review(rows,latest,commit=commit,ref=ref if phase=='published' else None,**{phase:data})


if __name__ == '__main__':
    unittest.main()
