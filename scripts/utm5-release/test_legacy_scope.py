"""Selection and resume checks. No binary downloads, installers or process inspection."""
from copy import deepcopy
from pathlib import Path
import sys
import tempfile
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import candidate as c

sys.path.insert(0,str(c.NEXT/'tests'))
import legacy_sources as archives
import legacy_lineage as lineage


class ArchiveScope(unittest.TestCase):
    def test_independent_hash_required_for_each_selected_start(self):
        with tempfile.TemporaryDirectory() as tmp:
            dirs = {}
            for v in archives.SOURCES:
                base=Path(tmp).resolve()/v
                base.mkdir()
                dirs['v'+v.replace('.','')] = base
            cases = [(None,None,6,775164946),('4.6.1',None,2,267137400),
                     ('4.6.1','installed',1,111248329),(None,'portable',3,453918592)]
            for version,lane,count,size in cases:
                args=SimpleNamespace(version=version,lane=lane,**dirs)
                with self.subTest(version=version,lane=lane),patch.object(
                    archives,'identify',side_effect=lambda p,k:p.parent.name) as check:
                    files=archives.selected_downloads(args)
                    self.assertEqual(len(files),count)
                    self.assertEqual(check.call_count,count)
                    self.assertEqual(sum(archives.SOURCES[v][l][1] for v,l in files),size)
                    for (v,l),path in files.items():
                        check.assert_any_call(path,l)
                        name='Portable.zip' if l=='portable' else 'Installer.exe'
                        self.assertEqual(path.name,'UEFN-Transaction-Manager-'+name)
            args=SimpleNamespace(version='4.6.1',lane='portable',v461=dirs['v461'])
            with patch.object(archives,'identify',return_value='4.6.0'),self.assertRaisesRegex(ValueError,'Different'):
                archives.selected_downloads(args)
            args.version=None
            with patch.object(archives,'identify',side_effect=AssertionError),self.assertRaisesRegex(ValueError,'v432'):
                archives.selected_downloads(args)

    def test_same_number_of_tags_cannot_hide_wrong_decisions(self):
        offer=dict(distributionVersion='5.0.0',sha256='5'*64)
        decisions={v:dict(revision=r,updateManager=int(v in ('4.6.0','4.6.1')),portableExtractor=int(v=='4.6.1'),
                          versionDecisions=7,invalidManifestsRefused=3) for v,r in lineage.REVISIONS.items()}
        result=dict(format='utm.legacy.source-check.1',fromTags=decisions,commonInputs=lineage.CONSTANT,
                    managers=lineage.MANAGERS,extractors=lineage.EXTRACTORS,updater='6.8.9',appId=archives.APP_ID,
                    metadata='private archive',offerVersion='5.0.0',offerSha256=offer['sha256'],
                    networkRequests=0,applicationLaunches=0,installerExecutions=0)
        lineage.check_record(result,offer)
        for key,value in dict(revision='0'*40,updateManager=0,portableExtractor=1,
                              versionDecisions=6,invalidManifestsRefused=0).items():
            broken=deepcopy(result)
            broken['fromTags']['4.6.0'][key]=value
            with self.subTest(key=key),self.assertRaises(ValueError):
                lineage.check_record(broken,offer)
        for field,value in dict(offerVersion='4.6.1',offerSha256='f'*64,installerExecutions=1,
                                metadata='fixture',networkRequests=False,managers=[]).items():
            with self.subTest(field=field),self.assertRaises(ValueError):
                lineage.check_record({**result,field:value},offer)
