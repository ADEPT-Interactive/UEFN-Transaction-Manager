"""Verbatim recovery and offline attribution checks for the standard library."""
from pathlib import Path as P
import hashlib,subprocess,sys
sys.path.insert(0,str(P(__file__).resolve().parents[1]))
from notice_index import index,restore,BLOCK,LINK,ENTRY

small=b'<body><pre>Once</pre></body>'
assert index(small)==small==restore(small)
repeat=b'<pre>'+b'A'*500+b'\r\n &lt;C&gt; \\1</pre>'
other=repeat.replace(b' &lt;',b'  &lt;')
raw=b'<body>'+repeat*2+other+b'</body>\r\n'
table=index(raw)
assert len(table)<len(raw) and table.count(repeat)==1 and other in table
assert restore(table)==raw and index(table)==table
for change in [table.replace(b'#utm-shared-license-1',b'#utm-shared-license-2',1),table.replace(repeat,other),table.replace(b'Notice 1',b'Notice 2'),table.replace(b'  &lt;',b' &lt;')]:
    try:restore(change)
    except ValueError:pass
    else:raise AssertionError('Damaged notice index accepted')

path=P(subprocess.check_output(['rustc','--print','sysroot'],text=True).strip())/'share/doc/rust/COPYRIGHT-library.html'
original=path.read_bytes()
compact=index(original)
assert restore(compact)==original
assert compact.count(b'<summary>')==original.count(b'<summary>')
assert set(BLOCK.findall(compact))==set(BLOCK.findall(original))
assert compact.count(b'<h3>')==original.count(b'<h3>')
print('Rust notices',hashlib.sha256(original).hexdigest(),len(original),'to',len(compact),
      'bytes,',len(LINK.findall(compact)),'references,',len(ENTRY.findall(compact)),'shared blocks. Exact reconstruction and corruption checks passed.')
