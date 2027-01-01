"""One inventory for local Windows and Linux GUI runs and the manual CI job."""
import sys

COMMON = (
    "ui lab review developer artwork compact labcompact reviewcompact developercompact artworkcompact "
    "labmedium developermedium checks checkscompact incoming incomingcompact settings settingscompact "
    "guides guidescompact regions regionscompact drafts draftscompact templates templatescompact "
    "saved savedcompact shared matrixpages matrixpagescompact themefailure"
).split()
WINDOWS_ONLY = (
    "access accesscompact accesscontrast accesscontrastcompact accessscale "
    "startupmiss startupack startupblank"
).split()
# The native startup diagnosis has a receipt and screenshot, but no renderer.
WINDOWS = [*COMMON, *WINDOWS_ONLY, "startupdead"]
# Targeted Test bench acceptance is explicitly separate from the full release gate.
WINDOWS_BENCH = [m for m in WINDOWS if m.startswith((
    "lab", "matrixpages", "saved", "shared", "review", "regions", "access", "themefailure", "settings"
))]

if __name__ == "__main__":
    if len(sys.argv) != 2 or sys.argv[1] not in ("windows", "windows-bench", "linux"):
        raise SystemExit("Choose windows, windows-bench or linux.")
    if len(set(WINDOWS)) != len(WINDOWS):
        raise ValueError("Duplicate acceptance scenario.")
    print(*({"windows": WINDOWS, "windows-bench": WINDOWS_BENCH, "linux": COMMON}[sys.argv[1]]), sep="\n")
