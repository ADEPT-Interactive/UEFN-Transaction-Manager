"""Generate the app's icon resources from original vectors. Needs resvg-py 0.5.0 only at design time."""
import hashlib
import struct
import sys
from pathlib import Path
import resvg_py

ROOT = Path(__file__).resolve().parent
OUT = ROOT.parent / 'target/brand'
SIZES = (16, 20, 24, 28, 32, 40, 48, 56, 64, 72, 80, 96, 128, 256)


def render(n):
    b = resvg_py.svg_to_bytes(svg_path=str(ROOT/'utm-mark.svg'), width=n, height=n)
    assert b.startswith(b'\x89PNG') and struct.unpack('>II', b[16:24]) == (n, n)
    assert b[24:26] == bytes([8, 6]), '8-bit RGBA required for the system icon'
    return b


def windows_icon(assets):
    # Per-monitor scaling should pick a precise source at common Windows DPI levels.
    pos = 6 + 16 * len(SIZES)
    directory = struct.pack('<HHH', 0, 1, len(SIZES))
    for n in SIZES:
        data = assets[n]
        directory += struct.pack('<BBBBHHII', n % 256, n % 256, 0, 0, 1, 32, len(data), pos)
        pos += len(data)
    return directory + b''.join(assets[n] for n in SIZES)


def lockup(dark):
    icon = (ROOT/'utm-mark.svg').read_text(encoding='utf8')
    word = (ROOT/'utm-wordmark.svg').read_text(encoding='utf8')
    if not dark:
        word = word.replace('#F4F9FF', '#0B2137')
    return ('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 978 256" width="978" height="256" role="img" aria-label="UTM">\n'
            + icon.replace('role="img" aria-label="UEFN Transaction Manager"', 'aria-hidden="true"')
            + word.replace('role="img" aria-label="UTM"', 'x="301" y="33" aria-hidden="true"')
                  .replace('width="356" height="100"', 'width="676" height="190"')
            + '</svg>\n').encode('utf8')


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    assets = {n: render(n) for n in (*SIZES, 512, 1024)}
    items = {'utm.ico': windows_icon(assets), 'utm-128.png': assets[128],
             'utm-on-dark.svg': lockup(True), 'utm-on-light.svg': lockup(False)}
    for name, data in items.items():
        p = ROOT / name
        if '--check' in sys.argv:
            if p.read_bytes() != data:
                raise SystemExit(f'Stale brand asset {name}')
        else:
            p.write_bytes(data)
        print(name, len(data), hashlib.sha256(data).hexdigest())
    for n, data in assets.items():
        (OUT/f'utm-{n}.png').write_bytes(data)


if __name__ == '__main__':
    main()
