"""核對已實際由 Windows→Linux→Windows Rust 核心重開的產物。"""
import hashlib
import json
from pathlib import Path
import re
import zipfile

root = Path(__file__).resolve().parents[1] / 'test-results' / 'portable'
projects = [root / name for name in ['fixture.frontbook', 'Linux重開.frontbook', 'Windows再開.frontbook']]
hashes = {path.name: hashlib.sha256(path.read_bytes()).hexdigest() for path in projects}
assert len(set(hashes.values())) == 1, hashes


def content(path):
    with zipfile.ZipFile(path) as archive:
        result = {name: archive.read(name) for name in archive.namelist()}
    for name, data in result.items():
        if name.endswith('.opf'):
            result[name] = re.sub(rb'(<meta property="dcterms:modified">)[^<]+', rb'\1TIME', data)
    return result


original = content(projects[0].with_suffix('.epub'))
for project in projects[1:]:
    assert content(project.with_suffix('.epub')) == original, project.name
(root / 'result.json').write_text(json.dumps({'project_sha256': hashes,
    'epub_entries_equal_except_modified_timestamp': True}, ensure_ascii=False, indent=2))
print('Windows→Linux→Windows：專案位元組一致；EPUB 所有項目除修改時間外一致。')
