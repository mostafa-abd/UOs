"""Which tags there are fewer of after saving: tags.py BEFORE AFTER (unpacked files)"""
import collections, pathlib, re, sys

def count(root):
    out = collections.Counter()
    for f in pathlib.Path(root).rglob('*.xml'):
        name = f.relative_to(root).as_posix()
        if not re.match(r'(word/(document|header|footer|footnotes|endnotes|comments)|xl/(worksheets|workbook|comments|tables|charts|drawings)|ppt/(slides/|notesSlides/|charts/))', name):
            continue
        text = re.sub(rb'<mc:Fallback.*?</mc:Fallback>', b'', f.read_bytes(), flags=re.S)
        out.update(m.decode() for m in re.findall(rb'<([A-Za-z][\w:.-]*)', text))
    return out

a, b = count(sys.argv[1]), count(sys.argv[2])
less = [(n - b[t], t, n) for t, n in a.items() if b[t] < n]
print(' '.join(f'{t}:{n}>{b[t]}' for d, t, n in sorted(less, reverse=True)[:28]))
