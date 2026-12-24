"""Writes THIRD-PARTY-LICENSES.txt, which the installer includes: python app/licenses.py"""
import json, os, re, subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
meta = json.loads(subprocess.check_output(['cargo', 'metadata', '--format-version', '1', '--locked', '--filter-platform', 'x86_64-pc-windows-msvc'], cwd=ROOT))
packages = {p['id']: p for p in meta['packages']}
nodes = {n['id']: n for n in meta['resolve']['nodes']}

# Everything that ends up in the program: normal dependencies only, no build tools
todo, used = [i for i, p in packages.items() if p['name'] == 'dropsill'], set()
while todo:
    i = todo.pop()
    if i in used: continue
    used.add(i)
    todo += [d['pkg'] for d in nodes[i]['deps'] if any(k['kind'] is None for k in d['dep_kinds'])]

# The JPEG library inside qpdf keeps its terms in a README
NAME = re.compile(r'^(licen[cs]e|copying|copyright|notice|unlicense|readme\.ijg|readme$)', re.I)
CODE = {'.rs', '.c', '.h', '.cc', '.hh', '.py', '.html', '.png'}
texts, table, missing = {}, [], []
for p in sorted((packages[i] for i in used if packages[i]['source']), key=lambda p: (p['name'], p['version'])):
    who = f"{p['name']} {p['version']}"
    base = Path(p['manifest_path']).parent
    # Also look deeper, for C and C++ libraries that come inside a package
    files = sorted(Path(d) / f for d, _, fs in os.walk(base) for f in fs if NAME.match(f) and Path(f).suffix.lower() not in CODE)
    table.append(f"{who}: {p['license'] or 'see below'}" + (f" ({p['repository']})" if p['repository'] else ''))
    if not files: missing.append(f"{who}: {p['license']}, by {re.sub(r' *<[^>]*>', '', ', '.join(p['authors'])) or 'its authors'}")
    for f in files:
        inside = f.parent.relative_to(base)
        texts.setdefault(f.read_text('utf-8', 'replace').replace('\r\n', '\n').strip(), []).append(who + (f' ({inside.as_posix()})' if str(inside) != '.' else ''))

line = '=' * 78
out = ['Dropsill contains code from the projects below. Thank you to everyone who made them.',
       'Projects under the MPL-2.0 are used unchanged; their source code is at the address next to the name.',
       'The formula that turns print colors into screen colors comes from pdf.js (Mozilla, Apache-2.0).', '', *table]
if missing: out += ['', 'These packages come without a license file of their own. The full text of the same license is further down:', '', *missing]
for t, who in sorted(texts.items(), key=lambda x: x[1][0]): out += ['', line, ', '.join(dict.fromkeys(who)), line, '', t]
(ROOT / 'THIRD-PARTY-LICENSES.txt').write_text('\n'.join(out) + '\n', 'utf-8', newline='\n')
print(len(table), 'packages,', len(texts), 'texts,', len(missing), 'without a file')
