"""Offline Actions check. Compare checked-out content without fetching a private source ZIP."""
import argparse
import json
import os
import re
import subprocess
import sys

import candidate as c


def match(files, raw, expected):
    c.require(re.fullmatch('[0-9a-f]{64}', expected) and c.sha(raw) == expected,
              'Use the independently approved candidate.json SHA-256.')
    pin = c.parse(raw)
    index = c.checksums(files)
    c.require(c.sha(index) == pin['manifestSha256'], 'Checkout does not match the reviewed source manifest')
    exact = c.descriptor(files, pin['commit'], pin['sha256'], pin['bytes'], index)
    c.require(exact == raw, 'Incorrect commit, version, lockfiles, counts or production input digest')
    return pin


def check(expected, native=None):
    c.require(__debug__, 'Use Python with assertions enabled')
    sys.path.insert(0, str(c.NEXT))
    try:
        from source_snapshot import collect
        from release_build import source_id
    finally:
        sys.path.pop(0)
    files = collect()
    pin = match(files, c.read(c.DESCRIPTOR), expected)
    c.require(c.PIN == pin and source_id() == pin['inputSha256'], 'Different build tree')
    c.checkout_filters(files)
    head = subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=c.ROOT, text=True).strip()
    c.require(re.fullmatch('[0-9a-f]{40}', head) and head == os.environ.get('GITHUB_SHA', head),
              'Dispatched commit differs from the checked-out commit')
    result = dict(format='utm.ci.content.1', checkedCommit=head, sourceCommit=pin['commit'],
                  descriptorSha256=expected, manifestSha256=pin['manifestSha256'], entries=pin['entries'],
                  inputSha256=pin['inputSha256'], locks=pin['locks'], sourceArchiveRead=False,
                  installation=False, publication=False)
    if native:
        receipt = c.TARGET / 'native-package.json'
        # This compares a local build and its bytes, never an independently
        # supplied customer package. The release readback uses its own pins.
        doc, _ = c.pair(receipt, files, c.parse(c.read(receipt))['sha256'])
        c.require(doc['target'] == native, 'Built for a different target')
        result['build'] = {k:doc[k] for k in ('target','compiler','sha256','manifestSha256','archiveBytes',
                                            'executableBytes','unpackedBytes','noticesBytes','binaries')}
    return result


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--descriptor-sha256', required=True)
    parser.add_argument('--native', choices=tuple(c.LOADERS))
    args = parser.parse_args()
    print(json.dumps(check(args.descriptor_sha256, args.native), sort_keys=True, indent=2))
