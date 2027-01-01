"""Offline controls for the receipt and UI driver. No desktop or service runs here."""
from copy import deepcopy
import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import Mock, patch

import candidate as c
from manual_check import agent_result

sys.path.insert(0, str(c.NEXT / 'tests'))
import linux_manual_agent as driver
import shared_session as session
import replay


def agent_observations(folder):
    with tempfile.TemporaryDirectory(prefix='utm-linux-ui-') as tmp:
        profile = Path(tmp).resolve()
        replay.prepare(profile)
        session.prepare(profile)
        hashes = session.fingerprint(profile)
    proof = dict(legacy=True, scoped=True, foreignCallerRefused=True, wrongProjectRefused=True,
                 staleRefused=True, checksAtVisibleRevision=True, simulatedPatchReadOnly=True,
                 unauthorizedSaveRefused=True, humanUndoCheckedByBoth=True, stage='draft only',
                 tools=15, matrixChecksReplayed=3, revisionSha256=c.sha(b'abcdef012345-2'),
                 originalHashes=hashes)
    # These sentinels check the reader's envelope, not PNG rendering.
    for k in ('agent-edit','agent-undo'):
        (folder/(k+'.png')).write_bytes(b'\x89PNG\r\n\x1a\n' + k.encode()*1100)
    path = folder/'agent.json'
    path.write_text(json.dumps(proof))
    return proof,path


class AgentGuards(unittest.TestCase):
    def test_gtk_numeric_fields_keep_role_label_and_identity(self):
        match = driver.field_matches
        self.assertTrue(match('Local TCP port','Local TCP port Use 0 for a free port.',None,
                              'spin button',{'Value'}))
        self.assertTrue(match('Local TCP port','Local TCP port','i_port','entry',{'EditableText','Text'}))
        self.assertTrue(match('Local TCP port','Local TCP port',None,'entry',{'Action','Text'}))
        self.assertTrue(match('Price','Price V-Bucks',None,'entry',{'Action','Text'}))
        self.assertTrue(match('Price','','price','text',{'EditableText','Text'}))
        self.assertTrue(match('Client format','Client format','i_config','combo box',{'Action'}))
        for bad in [('Local TCP port','Price','price','spin button',{'Value'}),
                    ('Local TCP port','Local TCP port',None,'label',{'Text'}),
                    ('Price','Price','newPrice','entry',{'EditableText','Text'}),
                    ('Price','Price',None,'text',{'Text'}),
                    ('Price','Price',None,'entry',{'Action'}),
                    ('Client format','MCP JSON',None,'button',{'Action'})]:
            self.assertFalse(match(*bad),bad)

    def test_route_binding_uses_the_tagged_config(self):
        legacy = c.parse(session.REFERENCE.read_bytes())['sample']
        scoped = deepcopy(legacy)
        scoped['mcpServers']['utm-mcp']['url'] += '/project/' + 'a'*24
        configs = dict(scoped=scoped, legacy=legacy)
        self.assertEqual(session.configurations(configs)['legacy'], (51234, '/mcp'))
        for changed in ('localhost', ':65536', ':80/', ':51235/', '/mcp', 'bad path', '?debug=1'):
            invalid = deepcopy(configs)
            route = invalid['scoped']['mcpServers']['utm-mcp']
            url = route['url']
            route['url'] = {'localhost':url.replace('127.0.0.1','localhost'),
                            ':65536':url.replace('51234','65536'),
                            ':80/':url.replace(':51234/',':80/'),
                            ':51235/':url.replace(':51234/',':51235/'),
                            '/mcp':url.split('/project/')[0]}.get(changed, url+changed)
            with self.subTest(changed=changed), self.assertRaises(AssertionError):
                session.configurations(invalid)
        with self.assertRaises(AssertionError):
            session.configurations(dict(legacy=scoped, scoped=legacy))

    def test_denial_is_not_interchangeable_with_other_failures(self):
        client = Mock()
        expected = 'CATALOG_REVISION_CONFLICT'
        for code in ('OPERATION_PREFLIGHT_STALE','HUMAN_EDIT_PENDING','CALLER_ACTIVITY_REQUIRED',None):
            client.call.return_value = {'error':{'code':code}}
            with self.assertRaises(AssertionError):
                session.rejected(client, 'apply_catalog_patch', expected)
        client.call.return_value = {'error':{'code':expected}}
        session.rejected(client, 'apply_catalog_patch', expected, dryRun=False)
        client.call.assert_called_with('apply_catalog_patch', deny=True, dryRun=False)

    def test_in_place_catalog_and_visible_revision(self):
        first = dict(revision='r1', savedRevision='r1', dirty=False, entitlements=[{'id':'existing'}])
        edit = dict(first, revision='r2', dirty=True)
        restored = dict(first, revision='r3', savedRevision='r3')
        session.verify_undo(first, edit, restored)
        for update in (dict(revision='r2',savedRevision='r2'), dict(revision='r1',savedRevision='r1'),
                       dict(savedRevision='r1'), dict(dirty=True), dict(entitlements=[])):
            with self.assertRaises(AssertionError):
                session.verify_undo(first, edit, {**restored, **update})
        for bad in [('Wrong',250,'abcdef012345-2'), (session.TITLE,350,'abcdef012345-2'),
                    (session.TITLE,250,'token')]:
            with self.assertRaises(AssertionError):
                driver.visible_offer(*bad)
        self.assertEqual(driver.visible_offer(session.TITLE,250,'abcdef012345-2')['name'],session.TITLE)

    def test_refuse_a_host_display_or_clipboard(self):
        with tempfile.TemporaryDirectory() as tmp, patch.dict('os.environ', {'TMPDIR':tmp}, clear=True):
            with self.assertRaises(SystemExit):
                driver.isolated(Path(tmp), Path(tmp))

    def test_only_sanitized_complete_evidence(self):
        src = {'next/tests/'+k:(c.NEXT/'tests'/k).read_bytes() for k in
               ('static.fixture','linux_manual_agent.py','shared_session.py')}
        with tempfile.TemporaryDirectory(prefix='utm-linux-ui-') as tmp:
            folder = Path(tmp).resolve()
            proof,path = agent_observations(folder)
            self.assertEqual(agent_result(folder,src)['proof'],proof)
            for change in (dict(token='unwanted'), dict(originalHashes={}), dict(foreignCallerRefused=False),
                           dict(humanUndoCheckedByBoth=False), dict(revisionSha256='other'), dict(tools=True)):
                path.write_text(json.dumps({**proof,**change}))
                with self.assertRaises(ValueError):
                    agent_result(folder,src)


if __name__ == '__main__':
    unittest.main()
