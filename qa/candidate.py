"""Identify the application sources and locked dependencies used in a QA run."""
from pathlib import Path
import hashlib

ROOT=Path(__file__).resolve().parents[1]
def candidate_id():
    paths=[ROOT/'Cargo.toml',ROOT/'Cargo.lock']
    for folder in ['crates','native','ui','src-tauri']:
        paths.extend(p for p in (ROOT/folder).rglob('*') if p.is_file() and 'gen' not in p.relative_to(ROOT).parts)
    result=hashlib.sha256()
    for p in sorted(paths):
        result.update(p.relative_to(ROOT).as_posix().encode()+b'\0')
        result.update(hashlib.sha256(p.read_bytes()).digest())
    return result.hexdigest()
