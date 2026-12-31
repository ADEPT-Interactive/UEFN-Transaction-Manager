#!/usr/bin/env python3
"""Install or remove this private candidate without touching other versions or user data."""
import hashlib
import os
from pathlib import Path
import shutil
import sys
import tempfile

SOURCE = Path(__file__).resolve().parent
NAME = "utm-studio-5-dev5-private"
HOME = Path(os.environ.get("HOME", ""))
DEST = HOME / ".local/opt" / NAME
ENTRY = Path(os.environ.get("XDG_DATA_HOME") or HOME / ".local/share") / "applications" / (NAME + ".desktop")


def require(ok, message):
    if not ok:
        raise SystemExit(message)


def safe_path(path):
    require(path.is_absolute() and ".." not in path.parts, f"Expected absolute path without .. in {path}")
    require(not any(c in str(path) for c in '\n\r\t%\\"$' + chr(96)), "Unsupported special character in user directory")
    for part in [path, *path.parents]:
        require(not part.is_symlink(), f"Refusing symlink at {part}")


def entry(index=None):
    if index is None:
        index = (SOURCE / "SHA256SUMS").read_bytes()
    return f"""[Desktop Entry]
Type=Application
Name=UEFN Transaction Manager 5 (Private)
Comment=UEFN Transaction Manager offline catalog editor
Exec="{DEST}/utm-studio"
Icon={DEST}/utm.png
Terminal=false
Categories=Development;
StartupNotify=false
X-UTM-Package={hashlib.sha256(index).hexdigest()}
""".encode()


def verify(root):
    manifest = root / "SHA256SUMS"
    require(not manifest.is_symlink() and manifest.is_file(), "Expected regular SHA256SUMS")
    require(manifest.stat().st_nlink == 1, "Linked manifest")
    files = {Path("SHA256SUMS")}
    dirs = set()
    index = manifest.read_bytes()
    for line in index.decode("ascii").splitlines():
        digest, name = line.split("  ", 1)
        rel = Path(name)
        require(not rel.is_absolute() and ".." not in rel.parts and rel.as_posix() == name and rel not in files, "Unsafe manifest")
        for parent in rel.parents:
            require(not (root / parent).is_symlink(), "Linked parent in manifest")
        files.add(rel)
        dirs.update(rel.parents)
        path = root / rel
        require(not path.is_symlink() and path.is_file() and path.stat().st_nlink == 1 and not (path.stat().st_mode & 0o6000) and hashlib.sha256(path.read_bytes()).hexdigest() == digest,
                f"Missing or modified file {name}")
    for path in root.rglob("*"):
        require(not path.is_symlink() and path.relative_to(root) in (dirs if path.is_dir() else files),
                f"Unexpected file or symlink {path}")
    required = ("native/utm", "native/utm-desktop", "utm-studio", "user-install.py")
    require({Path(x) for x in (*required, "native/UTM-RELEASE.json", "native/SHA256SUMS", "utm.png")} <= files, "Incomplete package")
    for exe in required:
        require(os.access(root / exe, os.X_OK), f"Missing executable permission on {exe}")
    return index


def temporary_prefix(data):
    # Bind the staging name to the package, install directory and exact menu
    # contents. A prior version or unrelated link cannot match this operation.
    return ".utm-menu-" + hashlib.sha256(data).hexdigest() + "-"


def publish_menu(data):
    # link() is atomic and cannot replace a menu item created during the copy.
    # The hidden staging file lives on the same filesystem as the menu.
    fp = tempfile.NamedTemporaryFile(dir=ENTRY.parent, prefix=temporary_prefix(data), suffix=".part", delete=False)
    temp = Path(fp.name)
    created = os.fstat(fp.fileno())
    try:
        with fp:
            fp.write(data)
            fp.flush()
            os.fsync(fp.fileno())
        os.link(temp, ENTRY)
    finally:
        if os.path.lexists(temp) and os.path.samestat(created, temp.lstat()):
            temp.unlink()


def exact_menu(data, links=1):
    require(not ENTRY.is_symlink() and ENTRY.is_file() and ENTRY.stat().st_nlink == links and
            ENTRY.stat().st_size == len(data) and ENTRY.read_bytes() == data,
            "Missing or changed menu entry. Keep custom entries and inspect them before proceeding.")


def finish_menu_link(data):
    # Only explicit repair from the original, matching extraction can finish
    # a crash between link(temp, ENTRY) and unlink(temp). Never remove ENTRY.
    exact_menu(data, 2)
    original = ENTRY.lstat()
    require(original.st_uid == ENTRY.parent.stat().st_uid, "Unexpected menu owner")
    for temp in ENTRY.parent.glob(temporary_prefix(data) + "*.part"):
        if not os.path.samestat(original, temp.lstat()):
            continue
        exact_menu(data, 2)
        require(os.path.samestat(original, ENTRY.lstat()) and os.path.samestat(original, temp.lstat()),
                "Menu changed during repair")
        temp.unlink()
        exact_menu(data)
        return
    raise SystemExit("Another link to the menu entry exists. Inspect it before proceeding.")


def matching_install():
    require(not DEST.is_symlink() and DEST.is_dir(), "No installation at the expected location")
    index = verify(DEST)
    require((SOURCE / "SHA256SUMS").read_bytes() == index,
            "Different package version. Use the original verified download.")
    return index


def install():
    require(not os.path.lexists(DEST) and not os.path.lexists(ENTRY),
            "Installation or menu item exists. For a missing item, use repair from the same download.")
    index = verify(SOURCE)
    with tempfile.TemporaryDirectory(dir=DEST.parent) as tmp:
        staged = Path(tmp) / "app"
        shutil.copytree(SOURCE, staged, symlinks=True)
        staged.chmod(0o700)
        require(verify(staged) == index and index == (SOURCE / "SHA256SUMS").read_bytes(),
                "Source changed while copying")
        data = entry(index)
        require(not os.path.lexists(DEST) and not os.path.lexists(ENTRY), "Another installation appeared")
        staged.rename(DEST)
    try:
        publish_menu(data)
    except OSError as exc:
        raise SystemExit(f"Application copied. Menu creation failed ({exc}). "
                         "Inspect the menu folder, then use repair from this same download.") from exc
    print("Installed", DEST, "and", ENTRY)


def repair():
    require(SOURCE != DEST, "Run repair from a freshly verified extraction of the same download.")
    index = verify(SOURCE)
    require(matching_install() == index, "Source changed during verification")
    data = entry(index)
    if os.path.lexists(ENTRY):
        if ENTRY.lstat().st_nlink == 2:
            finish_menu_link(data)
            print("Finished interrupted menu creation. The installed files and user state are unchanged.")
            return
        exact_menu(data)
        print("The application and menu entry already match.")
        return
    publish_menu(data)
    print("Restored the missing menu entry. The installed files and user state are unchanged.")


def uninstall():
    index = matching_install()
    data = entry(index)
    exact_menu(data)
    # Detach the *whole* validated copy before deletion. A failed recursive
    # cleanup cannot leave a half-removed app blocking the next installation.
    holder = Path(tempfile.mkdtemp(prefix="." + NAME + "-removing-", dir=DEST.parent))
    retired = holder / "app"
    try:
        ENTRY.unlink()
        try:
            DEST.rename(retired)
        except OSError:
            publish_menu(data)
            raise
    except OSError:
        if not retired.exists():
            holder.rmdir()
        raise
    try:
        require(verify(retired) == index, "Changed package")
        shutil.rmtree(retired)
        holder.rmdir()
    except (OSError, SystemExit, ValueError) as exc:
        raise SystemExit(f"Application detached. Inspect remaining files at {holder}. "
                         f"User state retained. {exc}") from exc
    print("Removed application and menu entry. User state retained.")


def main():
    require(sys.platform == "linux" and os.getuid() != 0, "Run as a normal Linux desktop user.")
    import fcntl

    actions = {"install": install, "repair": repair, "uninstall": uninstall}
    require(len(sys.argv) == 2 and sys.argv[1] in actions, "Use python3 user-install.py install, repair or uninstall")
    action = sys.argv[1]
    for path in (HOME, DEST, ENTRY):
        safe_path(path)
    require(HOME.is_dir() and HOME.stat().st_uid == os.getuid(), "Expected an owned home directory")
    require(DEST not in ENTRY.parents and ENTRY not in DEST.parents, "Conflicting directories")
    require(SOURCE not in DEST.parents and SOURCE not in ENTRY.parents and DEST not in SOURCE.parents, "Overlapping paths")
    if action == "install":
        DEST.parent.mkdir(mode=0o700, parents=True, exist_ok=True)
    if action != "uninstall":
        ENTRY.parent.mkdir(mode=0o700, parents=True, exist_ok=True)
    for folder in (DEST.parent, ENTRY.parent):
        require(folder.is_dir() and folder.stat().st_uid == os.getuid(), "Expected user-owned installation folders")
    lock = os.open(DEST.parent, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW)
    try:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        actions[action]()
    finally:
        os.close(lock)


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError) as error:
        sys.exit(str(error))
