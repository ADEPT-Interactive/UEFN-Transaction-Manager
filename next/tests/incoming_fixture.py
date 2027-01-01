"""Synthetic local files for the desktop host's one-time drop authorization tests."""
import json,shutil,sys
from pathlib import Path as P
from replay import prepare as make_project

def prepare(root):
    project=make_project(root)
    folder=root/'UTM-Studio'
    data=json.loads(P(__file__).with_name('catalog.json').read_bytes())
    data['bundles'][0]['items'][1]=None
    (folder/'broken.json').write_text(json.dumps(data))
    ops=[{'op':'update','group':'entitlements','id':'trail_crate','value':{'priceVBucks':600}}]
    (folder/'prices.json').write_text(json.dumps(ops))
    reference=json.loads(P(__file__).with_name('generated-cases.json').read_bytes())
    (folder/'old-fill.json').write_text(json.dumps(reference['inputs']['api']))
    shutil.copyfile(P(__file__).with_name('legacy-preset.json'),folder/'legacy-preset.json')
    shutil.copyfile(P(__file__).resolve().parents[2]/'electron/assets/adept-insignia.png',folder/'artwork.png')
    return project
if __name__=='__main__':print(prepare(P(sys.argv[1])))
