"""Prepare exact native UTM 5 release inputs for a future 4.x compatibility build.

This is not the private offline fixture builder, a complete installer, or an
update publisher. The normal release procedure must build and verify the
retained host with its existing production updater before any feed promotion.
"""
import argparse
import hashlib
import io
import json
from pathlib import Path, PurePosixPath
import stat
import zipfile

ARCHIVE_SIZE = 2_255_692
ARCHIVE_SHA256 = "3361bc4796ae8deb18a626eef11f714689eb89ab246735787f44c44711256d80"
RELEASE_TAG = "v5.0.0"
RELEASE_COMMIT = "e9f83791288eafa34786f6b9e458a1bffa82f933"
BINARY_PINS = {
    "utm.exe": {"size": 1252864, "sha256": "860eb6d12fae63f3c2ff384a1a2fc52bdf2eaf4a1d9dbd53bb1c8f9cb71f35d0"},
    "utm-desktop.exe": {"size": 3082240, "sha256": "ac3bc065853eb4669dee7cf1b112dbc803a3affcdd28d9c809496dbfbd1f541c"},
    "WebView2Loader.dll": {"size": 160880, "sha256": "86545b66cdb0603bc26b626fb9ad610cb6e71f28d468f5ea66df23b03dda96d5"},
}
LANE_PINS = {
    "windows-installed": "7c7b9ecb998bfb81f90f4e7b7f31034acbba0aea593a8127c1292835f4dc832d",
    "windows-portable": "26fdfabba7b0f7a9ca1933699d3a20751e68b6030c6ffd2881fe95423c3b32de",
}


def digest(data):
    return hashlib.sha256(data).hexdigest()


def require(condition, message):
    if not condition:
        raise ValueError(message)


def canonical(data):
    return json.dumps(data, sort_keys=True, separators=(",", ":")).encode("utf-8")


def manifest(lane):
    require(lane in LANE_PINS, "Unknown bridge lane")
    result = canonical(dict(format="utm.native.2", lane=lane, version="5.0.0",
                            loader="dynamic", arch="x86_64", files=BINARY_PINS))
    require(digest(result) == LANE_PINS[lane], "Bridge manifest pin drift")
    return result


def read_archive(archive):
    require(archive.is_file() and not archive.is_symlink(), "Expected a regular release archive")
    require(archive.stat().st_size == ARCHIVE_SIZE, "Wrong release archive size")
    data = archive.read_bytes()
    require(len(data) == ARCHIVE_SIZE and digest(data) == ARCHIVE_SHA256,
            "Wrong public UTM release digest")
    with zipfile.ZipFile(io.BytesIO(data)) as package:
        names = set()
        items = {}
        for member in package.infolist():
            name = member.filename
            path = PurePosixPath(name)
            mode = member.external_attr >> 16
            require(not member.is_dir() and not path.is_absolute() and
                    all(part not in ("", ".", "..") for part in name.split("/")) and
                    chr(92) not in name and ":" not in name and
                    not stat.S_ISLNK(mode) and name.casefold() not in names,
                    "Unexpected public archive entry")
            names.add(name.casefold())
            items[name] = package.read(member)
    release = json.loads(items["UTM-RELEASE.json"])
    require(release["format"] == "utm.offline.1" and release["version"] == "5.0.0" and
            release["os"] == "windows" and release["arch"] == "x86_64" and
            release["loader"] == "webview2-dynamic", "Unexpected public release metadata")
    for name, pin in BINARY_PINS.items():
        raw = items[name]
        require(len(raw) == pin["size"] and digest(raw) == pin["sha256"] and
                raw[:2] == b"MZ", "Native member digest mismatch")
    # Preserve the whole published notices/audit set, not just the binaries.
    attribution = {name: raw for name, raw in items.items()
                   if name in ("LICENSE", "DEPENDENCIES.md") or
                   name.startswith(("licenses/", "audit/"))}
    require({"LICENSE", "DEPENDENCIES.md", "licenses/crates.txt",
             "licenses/rust/MIT.txt", "audit/core.lock", "audit/studio.lock"}
            <= attribution.keys(), "Incomplete native attributions")
    return {name: items[name] for name in BINARY_PINS}, attribution


def prepare(archive, output):
    # Reject all wrong input before creating an output directory.
    files, attribution = read_archive(archive)
    manifests = {lane: manifest(lane) for lane in LANE_PINS}
    require(output.parent.is_dir() and output.parent.resolve() == output.parent.absolute(),
            "Use an existing non-redirected staging parent")
    require(not output.exists(), "Staging directory must be new")
    output.mkdir()
    for lane, raw in manifests.items():
        dest = output / lane / "native"
        dest.mkdir(parents=True)
        for name, binary in files.items():
            (dest / name).write_bytes(binary)
        (dest / "native.json").write_bytes(raw)
    for name, raw in sorted(attribution.items()):
        dest = output / "attribution" / Path(*PurePosixPath(name).parts)
        dest.parent.mkdir(parents=True, exist_ok=True)
        dest.write_bytes(raw)
    receipt = {
        "format": "utm.public-bridge-input.1", "releaseTag": RELEASE_TAG,
        "releaseCommit": RELEASE_COMMIT, "archiveSha256": ARCHIVE_SHA256,
        "archiveSize": ARCHIVE_SIZE, "nativePins": LANE_PINS,
        "binaries": BINARY_PINS,
        "attributions": {name: digest(raw) for name, raw in sorted(attribution.items())},
        "installerBuilt": False, "publicFeedChanged": False,
    }
    (output / "receipt.json").write_bytes(canonical(receipt))
    return receipt


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    print(json.dumps(prepare(args.archive, args.output), indent=2))
