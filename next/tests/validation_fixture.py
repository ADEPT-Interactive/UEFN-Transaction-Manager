"""Deliberately invalid authoring draft used by both desktop hosts."""
from pathlib import Path
import json,sys
def prepare(root):
    data=json.loads(Path(__file__).with_name("catalog.json").read_bytes())
    primary,box=data['entitlements']
    primary.pop('publicIdentity')
    primary.update(name="Founder's Pass",priceVBucks=425,description="Unlock the mountain tram.",shortDescription="Reach the summit.")
    primary["alternateOffers"][0].update(name="Weekend Pass",description="Access for 2 days")
    box.update(name="Supply Drop",shortDescription="Stock up at base camp.",description="Open one supply pack.",durationDescription="One use")
    box["flags"]["paidRandomItemOdds"]=""
    data["bundles"][0].update(name="Summit Starter Kit",description="Get XP with a pass and two packs.")
    data["storefrontMembership"]["focused"]=[dict(id="camp",name="Base Camp",verseKey="base_camp",entries=[{"bundleId":"kit"},{"entitlementId":"box"}])]
    dest=Path(root)/"Summit Workshop.json"
    with dest.open('x',encoding='utf8') as f:json.dump(data,f)
    return dest
if __name__=='__main__':print(prepare(sys.argv[1]))

