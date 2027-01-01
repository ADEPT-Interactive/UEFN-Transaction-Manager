"""Prepare exact download rows from two independently pinned comparisons. No HTTP or publication."""
import argparse
import json
from pathlib import Path
import re
import subprocess
import sys

import candidate as c
import manual as m
from candidate import PIN, read, require, sha, parse

sys.path.insert(0, str(c.NEXT / 'tests'))
from legacy_sources import SOURCES

REPO = 'ADEPT-Interactive/UEFN-Transaction-Manager'
RELEASES = f'https://github.com/{REPO}/releases'
API = f'https://api.github.com/repos/{REPO}'
LEGACY = '4.6.1'
NAMES = {'windows':m.WINDOWS_NAME, 'linux':m.LINUX_NAME + '.tar.xz'}
TAGS = {'manual':'v' + PIN['version'], 'legacy':'v' + LEGACY}


def digest(value):
    return isinstance(value,str) and re.fullmatch('[a-f0-9]{64}',value)


def url(tag, name):
    return RELEASES + '/download/' + tag + '/' + name


def existing_clients():
    old = SOURCES[LEGACY]
    require(old['revision'] == c.BASE and PIN['stableBase'] == c.BASE, 'Review the legacy release')
    files = {'installed':'UEFN-Transaction-Manager-Installer.exe',
             'portable':'UEFN-Transaction-Manager-Portable.zip'}
    return {lane:dict(name=name,url=url(TAGS['legacy'],name),bytes=old[lane][1],sha256=old[lane][0])
            for lane,name in files.items()}


def readback(raw, r, windows, src):
    """Verify the actual desktop download, without executing or extracting a member."""
    if windows:
        content = native = c.entries(raw, True)
    else:
        content = c.entries(raw, False, prefix=m.LINUX_NAME+'/', executable=m.delivery.EXEC)
        native = {name[7:]: body for name,body in content.items() if name.startswith('native/')}
        require(content == m.linux_layout(native, src), 'Different Linux launcher, installer or wrapper')
    byte_count = sum(map(len,content.values()))
    require(len(content) == r['entries'] and byte_count == r['extractedBytes']
            and sum(map(len,native.values())) == r['unpackedNativeBytes'], 'Download file count or expanded size')
    doc = r['baseline']
    require(doc['sha256'] == r['original'] and all(doc[key] == r[key] for key in ('binaries','compiler','target')),
            'Wrong native comparison identity')
    # The customer layout replaces three guides and adds one. Recover only those
    # original documents from the verified source, never from a download link.
    private = {k:v for k,v in native.items() if k not in ('UTM-RELEASE.json','SHA256SUMS','EXAMPLE.md')}
    for key in ('README.md','MIGRATION.md','OFFLINE-UPDATES.md'):
        private[key] = src['next/' + ('PORTABLE.md' if key=='README.md' else key)]
    m.finalize(private, PIN['version'], 'windows' if windows else 'linux', c.LOADERS[doc['target']])
    c.verify_pair(private, doc, src)
    expected, manifest = m.native_files(doc, private, src)
    require(native == expected and manifest == r['nativeManifest'], 'Customer manifest or package members differ')
    return byte_count, manifest


def asset(kind, comparison, expected_sha, path, src):
    require(digest(expected_sha) and sha(comparison) == expected_sha, 'Independent comparison digest required')
    r = parse(comparison)
    name = NAMES[kind]
    windows = kind == 'windows'
    names = {name} if windows else {name, m.PREFIX + '-Linux-x86_64-native.tar.xz'}
    require(r['format'] == 'utm.manual.rebuild.2' and r['execution'] is False and r['publication'] is False
            and r['source'] == PIN['sha256'] and r['inputSha256'] == PIN['inputSha256'],
            'Different source or wrong comparison')
    require(r['target'] in c.LOADERS and ('windows' in r['target']) == windows and
            path.name == r['name'] == name and set(r['identical']) == names,
            'Use only the two user downloads, never a bridge, a private build or a CLI-only archive')
    require(all(digest(value) for value in (r['nativeManifest'], r['reviewSha256'], r['original'],
                                            *r['identical'].values())), 'Incomplete comparison hashes')
    require(all(type(r[k]) is int and r[k]>0 for k in ('entries','archiveBytes','unpackedNativeBytes','extractedBytes'))
            and (r['extractedBytes'] == r['unpackedNativeBytes'] if windows else
                 r['extractedBytes'] > r['unpackedNativeBytes']), 'Incorrect extracted size')
    data = read(path, 32 * 1024**2)
    require(len(data) == r['archiveBytes'] and sha(data) == r['identical'][name], 'Customer archive changed')
    count, manifest = readback(data, r, windows, src)
    return dict(name=name, url=url(TAGS['manual'],name), bytes=len(data), extractedBytes=count,
                sha256=r['identical'][name], manifest='UTM-RELEASE.json' if windows else 'native/UTM-RELEASE.json',
                manifestSha256=manifest)


def inspect_release(data, tag, rows, draft=False, legacy=False):
    """Check an already obtained GitHub REST release response. No tokens, paths or IDs retained."""
    require(data['tag_name'] == tag and data['draft'] is draft and data['prerelease'] is False,
            'Unexpected release tag or visibility')
    number = data.get('id')
    require(type(number) is int and number>0 and data.get('url')==f'{API}/releases/{number}' and
            data.get('assets_url')==f'{API}/releases/{number}/assets','Wrong repository or release API identity')
    if not draft:
        require(data['html_url'] == RELEASES + '/tag/' + tag, 'Wrong repository or release link')
    listed = data['assets']
    actual = {row['name']:row for row in listed}
    expected = {row['name']:row for row in rows.values()}
    require(len(listed) == len(actual) and (set(expected) <= actual.keys() if legacy else set(actual)==set(expected)),
            'Missing, duplicated or unexpected release files')
    seen = set()
    for name, row in expected.items():
        item = actual[name]
        asset_id = item.get('id')
        require(type(asset_id) is int and asset_id>0 and asset_id not in seen and
                item.get('url')==f'{API}/releases/assets/{asset_id}','Wrong repository or asset API identity')
        seen.add(asset_id)
        require(item['state']=='uploaded' and item['size']==row['bytes'] and
                item.get('digest') == 'sha256:' + row['sha256'], 'Remote asset identity ' + name)
        # A draft can have a temporary GitHub download URL.
        if not draft:
            require(item['browser_download_url']==row['url'], 'Different public download URL')


def check_target(commit, draft, ref, annotation):
    """A release target is ignored after the tag exists. Resolve the actual tag in that case."""
    tag = TAGS['manual']
    require(isinstance(commit,str) and re.fullmatch('[0-9a-f]{40}',commit),
            'Expected the full reviewed CI commit')
    if ref is None:
        require(draft is not None and annotation is None and draft.get('target_commitish')==commit,
                'Supply the existing Git tag, or a pre-tag draft targeting the reviewed commit')
        return 'draft-target'
    require(ref.get('ref')=='refs/tags/'+tag and ref.get('url')==API+'/git/refs/tags/'+tag,
            'Wrong repository or Git ref')
    obj = ref['object']
    if obj['type']=='tag':
        tag_id = obj['sha']
        require(re.fullmatch('[0-9a-f]{40}',tag_id) and annotation is not None and
                annotation.get('sha')==tag_id and annotation.get('tag')==tag and
                annotation.get('url')==obj['url']==API+'/git/tags/'+tag_id, 'Wrong annotated tag object')
        obj = annotation['object']
    else:
        require(annotation is None, 'Unexpected tag object')
    require(obj['type']=='commit' and obj['sha']==commit and obj.get('url')==API+'/git/commits/'+commit,
            'Tag does not point to the reviewed commit')
    return 'annotated-tag' if annotation else 'lightweight-tag'


def review(assets, latest=None, draft=None, published=None, *, commit=None, ref=None, annotation=None):
    require(set(assets)==set(NAMES) and not (draft is not None and published is not None),
            'Review the two desktop assets at one publication stage')
    require(all(assets[key]['name']==name and assets[key]['url']==url(TAGS['manual'],name)
                for key,name in NAMES.items()), 'Unexpected customer download URL')
    legacy = existing_clients()
    if latest is not None:
        inspect_release(latest,TAGS['legacy'],legacy,legacy=True)
    if draft is not None:
        inspect_release(draft,TAGS['manual'],assets,draft=True)
    if published is not None:
        inspect_release(published,TAGS['manual'],assets)
    binding = None
    if draft is not None or published is not None:
        require(latest is not None,'Verify the 4.x latest fallback alongside the proposed release')
        binding = check_target(commit, draft, ref, annotation)
    else:
        require(commit is None and ref is None and annotation is None,'Expected release metadata for this commit')
    return dict(format='utm.download.review.1', version=PIN['version'], tag=TAGS['manual'],
                manual=assets, legacyVersion=LEGACY, legacy=legacy, makeLatest=False, stableUpdate=False,
                reviewedCommit=commit, targetEvidence=binding,
                metadataChecked=dict(legacyLatest=latest is not None,draft=draft is not None,
                                     published=published is not None), publicationAuthorized=False)


def notes(record):
    w, l = (record['manual'][platform] for platform in ('windows','linux'))
    old = record['legacy']
    def item(title, row):
        return (f"| [{title}]({row['url']}) | {row['bytes']:,} | {row['extractedBytes']:,} |")
    def pins(row):
        char = chr(96)
        return (f"**{row['name']}**\n\n"
                f"- Archive SHA-256 {char}{row['sha256']}{char}\n"
                f"- {char}{row['manifest']}{char} SHA-256 {char}{row['manifestSha256']}{char}")
    return f"""# UEFN Transaction Manager {record['version']}

Build an island store, preview it for different players and compare a price change before saving. Try **Explore Summit Isles** to see how the same pass behaves for a new player and someone who already owns it. The example runs locally and makes no real purchases.

| Desktop download | Download bytes | Extracted file bytes |
| --- | ---: | ---: |
{item('Windows x64 ZIP',w)}
{item('Linux x86-64 desktop archive',l)}

Extract the whole archive into a new folder. On Windows open **utm-desktop.exe** with the system WebView2 runtime available. On Linux use **./utm-studio --check** in a graphical session and then **./utm-studio --example**. The Linux desktop uses system GTK 3 and WebKitGTK 4.1. File sizes exclude those runtimes. UEFN through Wine remains unverified.

## Already using UTM 4.x?

While the catalog is still open, choose **Tools → Export JSON preset**. Preserve your project and settings before trying a copy. Keep the [Windows installer]({old['installed']['url']}) or [portable ZIP]({old['portable']['url']}) for UTM {LEGACY}. These UTM 5 downloads run separately. Never extract them over your 4.x folder or use them with a 4.x updater.

## Verify your download

Compare the archive hash with a trusted reference before extracting. Use the separate manifest hash for **Offline updates** inside UTM.

{pins(w)}

{pins(l)}
"""


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for platform in NAMES:
        parser.add_argument('--'+platform, type=Path, required=True)
        parser.add_argument('--'+platform+'-comparison', type=Path, required=True)
        parser.add_argument('--'+platform+'-comparison-sha256', required=True)
    parser.add_argument('--latest-json', type=Path, help='Read-only captured GitHub latest release metadata')
    stage = parser.add_mutually_exclusive_group()
    stage.add_argument('--draft-json', type=Path)
    stage.add_argument('--published-json', type=Path)
    parser.add_argument('--verified-commit',help='Full Git SHA checked by both UTM 5 CI jobs')
    parser.add_argument('--tag-ref-json',type=Path,help='Saved GitHub REST ref for the existing release tag')
    parser.add_argument('--annotated-tag-json',type=Path,help='Saved GitHub Git tag object for an annotated ref')
    parser.add_argument('--notes',action='store_true',help='Print the customer-facing text for private review')
    args = parser.parse_args()
    src = c.source(c.TARGET / PIN['archive'], checkout=True)
    if args.verified_commit:
        head = subprocess.check_output(['git','rev-parse','HEAD'],cwd=c.ROOT,text=True).strip()
        require(args.verified_commit==head,'Review the checkout used in the successful CI jobs')
        c.git_members(src,head)
        require(c.read(c.DESCRIPTOR)==subprocess.check_output(
                ['git','show',head+':scripts/utm5-release/candidate.json'],cwd=c.ROOT),'Descriptor differs from CI')
    rows = {key:asset(key, read(getattr(args,key + '_comparison')),
                      getattr(args,key + '_comparison_sha256'),getattr(args,key),src) for key in NAMES}

    def metadata(path):
        return parse(read(path)) if path else None
    result = review(rows,metadata(args.latest_json),metadata(args.draft_json),metadata(args.published_json),
                    commit=args.verified_commit,ref=metadata(args.tag_ref_json),annotation=metadata(args.annotated_tag_json))
    print(notes(result) if args.notes else json.dumps(result,indent=2))


if __name__=='__main__':
    main()
