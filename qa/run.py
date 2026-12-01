"""Run the platform QA tasks and preserve evidence under artifacts/qa."""
import argparse
import hashlib
import json
from pathlib import Path
import platform
import re
import subprocess
import sys
import tempfile
from fixtures.generate import build_profile, HERE

ROOT = HERE.parents[1]


def write(path, value):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(value, indent=2, ensure_ascii=False)+'\n', encoding='utf8')


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def check_expected(actual, expected, name):
    if actual != expected:
        raise ValueError(f'{name}: expected {expected!r}, actual {actual!r}')


def baseline(out):
    expected = json.loads((HERE/'expected.json').read_text())['demo']
    with tempfile.TemporaryDirectory() as tmp:
        demo = build_profile('demo', Path(tmp)/'demo')
        counts = dict.fromkeys(expected['occurrences'], 0)
        numbers = {}
        for path in sorted(demo.rglob('*')):
            if path.is_dir():
                continue
            hits = []
            for n, line in enumerate(path.read_text(encoding='utf8').splitlines(),1):
                if any(term in line for term in counts):
                    hits.append(n)
                    for term in counts:
                        counts[term] += line.count(term)
            if hits:
                numbers[path.relative_to(demo).as_posix()] = hits
        actual = dict(groups=len(numbers),lines=sum(map(len,numbers.values())),
                      occurrences=counts,lineNumbers=numbers)
        check_expected(actual,expected,'demo')
        metadata = json.loads((HERE/'rar/manifest.json').read_text())
        for name, fixture in metadata.items():
            check_expected(digest(HERE/'rar'/name),fixture['sha256'],name)
        hashes = {}
        for i in range(2):
            mixed = build_profile('mixed',Path(tmp)/str(i))
            hashes[i] = {p.name:digest(p) for p in mixed.iterdir()}
        check_expected(hashes[0],hashes[1],'fixture determinism')
        write(out/'fixtures.json',dict(demo=actual,mixed=hashes[0]))
        corrupt = Path(tmp)/'rar4.rar'
        corrupt.write_bytes((HERE/'rar/rar4.rar').read_bytes()[:12])
        failures = []
        for a,e,n in [(actual,dict(expected,lines=11),'demo.lines'),
                      (digest(corrupt),metadata['rar4.rar']['sha256'],'rar4.rar')]:
            try:
                check_expected(a,e,n)
            except ValueError as error:
                failures.append(str(error))
        check_expected(len(failures),2,'injected failures detected')
        write(out/'mismatch.json',failures)
    run(['node','qa/prototype/capture.mjs',str(out/'prototype')],out)
    return actual


def run(args,out):
    with (out/'commands.log').open('a',encoding='utf8') as log:
        print(args,file=log,flush=True)
        subprocess.run(args,cwd=ROOT,stdout=log,stderr=subprocess.STDOUT,check=True)


from backend import workspace, rust_test
from candidate import candidate_id
from desktop import checks
from perf.run import benchmark
from release.installed import installed

TASKS = {'T01': baseline,'T02': workspace,'T03': rust_test('config'),'T04': rust_test('text_input'),
         'T05':rust_test('matcher'),'T06':rust_test('archives'),'T07':rust_test('archive_cache'),
         'T08':rust_test('jobs'),'T09':rust_test('result_pages'),'T10':rust_test('cli','litegrep-cli'),
         'T11':checks.t11,'T12':checks.t12,'T13':checks.t13,'T14':checks.t14,'T15':benchmark,'T16':installed}


def run_task(task,base):
    out = base/task
    out.mkdir(parents=True,exist_ok=True)
    record = {'task':task,'candidate':candidate_id(),'command':sys.argv,'python':sys.version,'platform':platform.platform()}
    for log in ['commands.log','build.log','native-build.log']:
        if (out/log).exists():(out/log).unlink()
    try:
        record['observed'] = TASKS[task](out)
        record['status'] = 'passed'
    except Exception as exc:
        record.update(status='failed',error=str(exc))
    record['evidence']={p.relative_to(out).as_posix():digest(p) for p in out.rglob('*') if p.is_file() and p.name!='qa.json'}
    write(out/'qa.json',record)
    print(task, record['status'],record.get('error',''))
    return record['status']=='passed'


if __name__ == '__main__':
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--run',required=True,type=lambda s:s if re.fullmatch(r'[\w-]+',s) else parser.error('invalid run id'))
    parser.add_argument('--task',required=True,choices=['all',*TASKS])
    args=parser.parse_args()
    target={'Darwin':'macos','Linux':'linux','Windows':'windows'}[platform.system()]
    arch={'aarch64':'arm64','arm64':'arm64','x86_64':'x64','amd64':'x64'}[platform.machine().lower()]
    base=ROOT/'artifacts/qa'/args.run/f'{target}-{arch}'
    tasks=list(TASKS) if args.task=='all' else [args.task]
    passed=all([run_task(task,base) for task in tasks])
    pending=[f'T{n:02}' for n in range(1,17) if f'T{n:02}' not in TASKS]
    if args.task=='all' and pending:
        print('Pending:',', '.join(pending))
        passed=False
    sys.exit(0 if passed else 1)
