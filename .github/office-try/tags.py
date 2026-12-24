"""What is different after saving: tags.py BEFORE AFTER (unpacked files). Text, fields, and tags that are fewer or more."""
import collections, pathlib, re, sys

PARTS = r'(word/(document|header|footer|footnotes|endnotes|comments)|xl/(worksheets|workbook|comments|tables|charts|drawings)|ppt/(slides/|notesSlides/|charts/))'

def read(root):
    tags, words, fields = collections.Counter(), collections.Counter(), collections.Counter()
    shared = pathlib.Path(root, 'xl/sharedStrings.xml')
    for f in sorted(pathlib.Path(root).rglob('*.xml')):
        name = f.relative_to(root).as_posix()
        if f != shared and not re.match(PARTS, name):
            continue
        text = re.sub(rb'<mc:Fallback.*?</mc:Fallback>', b'', f.read_bytes(), flags=re.S).decode('utf8', 'replace')
        tags.update(re.findall(r'<([A-Za-z][\w:.-]*)', text))
        for p in re.split(r'</(?:w:p|a:p|si|is)>', text):
            words.update(''.join(re.findall(r'<(?:w:t|w:delText|a:t|t|m:t)(?: [^>]*)?>([^<]*)<', p)).split())
        code = ''.join(a or '\n' for a in re.findall(r'<w:(?:instrText[^>]*>([^<]*)<|fldChar [^>]*"begin")', text))
        fields.update(c.split()[0].upper() for c in code.split('\n') + re.findall(r'<w:fldSimple[^>]*w:instr="([^"]*)"', text) if c.strip())
    return tags, words, fields

(ta, wa, fa), (tb, wb, fb) = read(sys.argv[1]), read(sys.argv[2])
gone = wa - wb
print(f'words {sum(wa.values())} gone {sum(gone.values())}:', ' '.join(list(gone)[:20])[:200])
print('   fields', dict(fa), '->', dict(fb))
show = lambda c: ' '.join(f'{t}:{n}' for t, n in c.most_common(24))
print('   fewer', show(ta - tb))
print('   more', show(tb - ta))
