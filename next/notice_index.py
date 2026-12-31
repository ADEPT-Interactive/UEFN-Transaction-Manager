"""Factor byte-identical <pre> blocks in Rust's trusted, local COPYRIGHT-library.html.

Each original file and crate attribution stays put, immediately beside its
license or a local link to the identical text. No active code or external
reader is required. Reconstitute the toolchain file and compare every byte
before accepting the smaller representation.
"""
from collections import Counter
from hashlib import sha256
import re

PREFIX=b'utm-shared-license-'
START=b'<!-- utm-notice-index-v1 '
END=b'<!-- end-utm-notice-index -->\n'
BLOCK=re.compile(rb'<pre>.*?</pre>',re.S)
LINK=re.compile(rb'<a href="#utm-shared-license-([1-9][0-9]*)">Read full notice \1</a>')
ENTRY=re.compile(rb'<h3 id="utm-shared-license-([1-9][0-9]*)">Notice \1</h3>\n(<pre>.*?</pre>)\n',re.S)
HEADING=b'<h2>Shared license text</h2>\n<p>Identical notices appear once. Each link above points to the complete text. Use Back to return to its package.</p>\n'

def digest(blob):
    return sha256(blob).hexdigest().encode('ascii')

def index(source):
    if any(x in source for x in [PREFIX,START,END]) or source.count(b'</body>')!=1:
        return source
    counts=Counter(BLOCK.findall(source))
    entries={s:i for i,s in enumerate((b for b,n in counts.items() if n>1 and len(b)>256),start=1)}
    if not entries:return source
    def substitute(m):
        block=m[0]
        return (b'<a href="#utm-shared-license-%d">Read full notice %d</a>'%(entries[block],entries[block])
                if block in entries else block)
    appendix=bytearray(START+digest(source)+b' -->\n'+HEADING)
    for block,i in entries.items():
        appendix.extend(b'<h3 id="utm-shared-license-%d">Notice %d</h3>\n'%(i,i))
        appendix.extend(block+b'\n')
    appendix.extend(END)
    small=BLOCK.sub(substitute,source).replace(b'</body>',bytes(appendix)+b'</body>')
    if len(small)>=len(source):return source
    if restore(small)!=source:raise ValueError('The complete toolchain copyright must round-trip without modification')
    return small

def restore(doc):
    if START not in doc:return doc
    head,_,tail=doc.partition(START)
    marker,sep,tail=tail.partition(b' -->\n')
    appendix,end,footer=tail.partition(END)
    if not sep or not end or not appendix.startswith(HEADING) or not footer.startswith(b'</body>'):
        raise ValueError('Invalid license index')
    blocks={}
    pos=len(HEADING)
    while pos<len(appendix):
        m=ENTRY.match(appendix,pos)
        if not m or m[1]!=str(len(blocks)+1).encode():raise ValueError('Invalid license heading')
        blocks[m[1]]=m[2]
        pos=m.end()
    references=Counter(LINK.findall(head))
    if not blocks or set(references)!=set(blocks) or min(references.values())<2:
        raise ValueError('Unmatched shared license')
    raw=LINK.sub(lambda m:blocks[m[1]],head)+footer
    if digest(raw)!=marker:raise ValueError('Reconstructed notices differ from the toolchain')
    return raw
