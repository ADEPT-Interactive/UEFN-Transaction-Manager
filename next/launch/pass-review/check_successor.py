"""Run the real checkout's inventory renderer with synthetic data. No desktop, editor or IPC."""
from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
NEXT = HERE.parents[1]
STUDIO = NEXT / 'studio/src'
OUT = NEXT / 'target/ownership-offline'


def read(name):
    return (HERE / name).read_text(encoding='utf-8')


def between(text, start, stop):
    if text.count(start) != 1:
        raise ValueError('Missing or ambiguous source boundary: ' + start)
    a = text.index(start)
    return text[a:text.index(stop, a + len(start))]


def write(name, data):
    raw = data.encode()
    path = OUT / name
    if not path.is_file() or path.read_bytes() != raw:
        path.write_bytes(raw)
    print(name, hashlib.sha256(raw).hexdigest(), flush=True)


def build(source, extra=False):
    app, art, lab = [source[name + '.js'] for name in ('app', 'art', 'lab')]
    program = [app[:app.index('let studioPresented=')],
               between(app, 'function btn(', 'function tool('),
               lab[:lab.index('const namesFor=')],
               art[:art.index('const mark=')], source['matrix.js'],
               'state={catalog:' + read('workflow/catalog.json') + '}; rebuild();']
    tests = read('inventory-tests.js')
    if not extra:
        return '\n'.join(program + [tests])

    # Include the actual trace, saved previews, keyboard code and both new acceptance
    # sequences. Only inputs, top-level redraw, dialog shell and IPC are substituted.
    driver = source['acceptance.js']
    extra_driver = read('review-flow.js')
    parts = {
        'CLICK': between(driver, ' const click=async(selector)=>{', ' const edit=(id,val)=>'),
        'CAPACITY': between(driver, "     const capacityIndex=testRun.cases.findIndex(c=>c.case==='capacity');",
                            "     await choose('matrixBack');await choose('matrixSave');"),
        'HELD': between(driver, '     const fromOwned=', "     await choose('matrixPlay',$('.matrixCell').dataset.k);"),
    }
    for tag, part in parts.items():
        token = '/* ' + tag + ' */'
        if extra_driver.count(token) != 1:
            raise ValueError('Missing driver step ' + tag)
        extra_driver = extra_driver.replace(token, part)
    program.extend([
        between(app, 'function tool(', 'function navItem('),
        between(app, 'function money(', 'function storeCount('),
        next(line for line in art.splitlines() if line.startswith('const buck=')),
        between(lab, 'function mockPrice(', 'function shelfTile('),
        between(lab, 'function resultCard(', 'function benchPage('),
        source['saved.js'][:source['saved.js'].index('function checkCards(')],
        between(tests, 'function sample(', 'function art('),
        extra_driver,
    ])
    return '\n'.join(program)


def page(source, js):
    style = source['style.css']
    css = '\n'.join([style[:style.index('body,html,#app')], *style.splitlines()[20:32],
                     source['design.css'].split('#surface{')[0], source['matrix.css']])
    if '</script' in js.lower() or '</style' in css.lower():
        raise ValueError('Inline content would escape its element')
    return read('inventory-test.in').replace('%%CSS%%', css).replace('%%JS%%', js)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--dom', action='store_true', help='Write local browser test pages to next/target')
    args = parser.parse_args()
    names = ('app.js', 'art.js', 'matrix.js', 'matrix.css', 'lab.js', 'saved.js',
             'acceptance.js', 'style.css', 'design.css')
    source = {name: (STUDIO / name).read_text('utf-8') for name in names}
    for name in ('matrix.js', 'lab.js', 'saved.js', 'acceptance.js'):
        subprocess.run(['node', '--check', str(STUDIO / name)], timeout=12, check=True)
    js = build(source)
    subprocess.run(['node', '-'], input=("const document={addEventListener(){}};\n" + js).encode(),
                   timeout=12, check=True)
    subprocess.run([sys.executable, '-B', str(HERE / 'workflow/test_agent_review.py')],
                   timeout=15, check=True)
    # The human-facing instructions must use the exact same IDs as the requests.
    sys.path.insert(0, str(HERE / 'workflow'))
    from agent_review import inputs
    for name, obj in inputs().items():
        if json.loads(read('workflow/' + name + '.json')) != obj:
            raise ValueError('Inconsistent agent request: ' + name)
    item = json.loads(read('workflow/catalog.json'))['entitlements'][0]
    for row in (item, item['alternateOffers'][0]):
        table_row = '| {} | {} | {} | {} |'.format(row['name'], *('`'+v+'`' for v in
                 (row['verseKey'], row['id'], item['id'])))
        if table_row not in read('workflow/README.md'):
            raise ValueError('Wrong ID or Verse key: ' + row['name'])
    print('PASS five requests and both catalog references', flush=True)
    if args.dom:
        OUT.mkdir(parents=True, exist_ok=True)
        dom = read('inventory-dom.js')
        if '</script' in dom.lower():
            raise ValueError('Unsafe driver text')
        # Mirror the original driver's visible result to the automated offline viewer.
        mirror = """const result = document.querySelector('#stats');
        new MutationObserver(() => console.info(result.textContent))
            .observe(result, {childList:true});"""
        basic = page(source, js).replace('</html>', '<script>' + mirror + '\n' + dom + '</script></html>')
        extended = page(source, build(source, extra=True))
        write('inventory.html', basic)
        write('review-flow.html', extended)


if __name__ == '__main__':
    main()
