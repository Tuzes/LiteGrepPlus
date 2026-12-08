from pathlib import Path
import hashlib

EXPECTED={'index.html':'81cf49ac1a3db8a5d4d3fb5951d491bab1d6c83f48171e88daf61af8cf0af575',
          '功能清单.txt':'dde3ae3388858087c96df8dd7887f52d832e6485ed6f50bf39e035fb2bec262b'}


def verify(root,assets):
    for name,want in EXPECTED.items():
        contents=(root/name).read_bytes()
        assert want in {hashlib.sha256(data).hexdigest() for data in (contents, contents.replace(b'\r\n',b'\n'))},name
    page=assets/'index.html'
    if not page.is_file():raise FileNotFoundError(f'Missing frontend entry {page}')
    for name in ['styles.css','keywords.js','settings.js','scope.js','layout.js','guide.js','results.js','bridge.js','source-view.js','virtual-list.js','search.js']:
        assert (assets/name).is_file() and name in page.read_text(encoding='utf8'),name
    return dict(prototype=EXPECTED,frontend=str(page),desktop='src-tauri/src/lib.rs::run',cli='crates/litegrep-cli/src/main.rs::run')
