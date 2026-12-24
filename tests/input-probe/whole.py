import os, re, sys
out = sys.argv[1]
text = open(f'{out}/us-ara.txt').read()
parts = {}
for kind in ['xkb_keycodes', 'xkb_types', 'xkb_compatibility', 'xkb_symbols']:
    at = text.index(kind)
    depth, i = 0, text.index('{', at)
    start = i
    while True:
        if text[i] == '{': depth += 1
        if text[i] == '}':
            depth -= 1
            if depth == 0: break
        i += 1
    parts[kind] = f'{kind} "all" ' + text[start:i + 1] + ';\n'
for folder, kind in [('keycodes', 'xkb_keycodes'), ('types', 'xkb_types'), ('compat', 'xkb_compatibility'), ('symbols', 'xkb_symbols')]:
    os.makedirs(f'{out}/xkb/{folder}', exist_ok=True)
    open(f'{out}/xkb/{folder}/universal_os', 'w').write(parts[kind])
os.makedirs(f'{out}/xkb/rules', exist_ok=True)
open(f'{out}/xkb/rules/universal_os', 'w').write('''! model = keycodes
  * = universal_os

! model = types
  * = universal_os

! model = compat
  * = universal_os

! model = symbols
  * = universal_os
''')
