"""Disposable multi-page catalog, including both kinds of consumption behavior."""
from pathlib import Path
import json
import sys


def prepare(root):
    data = json.loads(Path(__file__).with_name("catalog.json").read_bytes())
    base = data["entitlements"][1]
    places = ["Summit", "Glacier", "Pine Valley", "Trailhead", "Base Camp"]
    names = ["Lantern Oil", "Trail Rations", "Frost Ward", "Scout Flare", "Climbing Chalk"]
    offers = []
    for i in range(25):
        place, supply = places[i // 5], names[i % 5]
        ident = f"provision_{i+1:02}"
        offer = dict(base, id=ident, verseKey=ident, name=f"{place} {supply}",
                     shortDescription=supply, description=f"One charge of {supply} for {place}.",
                     priceVBucks=150 + 50 * (i % 7), autoConsume=i % 2 == 0,
                     flags={"consequentialToGameplay": True, "paidArea": False,
                            "paidRandomItem": False, "paidRandomItemOdds": ""})
        offers.append(offer)
    data.update(entitlements=offers, bundles=[], storefrontMembership={
        "allOffers": [{"entitlementId": o["id"]} for o in offers], "focused": []})
    dest = Path(root) / "Alpine Provisions.json"
    with dest.open("x", encoding="utf-8") as stream:
        json.dump(data, stream)
    return dest


if __name__ == "__main__":
    print(prepare(sys.argv[1]))
