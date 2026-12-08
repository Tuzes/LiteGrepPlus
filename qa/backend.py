from pathlib import Path
import json
import os
import shutil
import signal
import subprocess
import sys
import tempfile
from fixtures.generate import build_profile
from workspace.entrypoints import verify

ROOT=Path(__file__).resolve().parents[1]


def save(path,value):
    path.write_text(json.dumps(value,indent=2,ensure_ascii=False),encoding='utf8')


def call(args,out,env=None,success=True,log='commands.log'):
    result=subprocess.run(list(map(str,args)),cwd=ROOT,env=dict(os.environ,**(env or {})),stdout=subprocess.PIPE,stderr=subprocess.PIPE)
    with (out/log).open('ab') as f:
        f.write((repr(list(map(str,args)))+'\n').encode());f.write(result.stdout);f.write(result.stderr)
    if success:result.check_returncode()
    return result


def workspace(out):
    call(['cargo','check','--workspace','--locked'],out,log='build.log')
    call(['cargo','run','-p','litegrep-cli','--locked','--','--help'],out,log='build.log')
    call(['cargo','build','--workspace','--release','--locked','--features','litegrep-desktop/custom-protocol'],out,log='build.log')
    save(out/'entrypoints.json',verify(ROOT,ROOT/'ui'))
    with tempfile.TemporaryDirectory() as tmp:
        try:verify(ROOT,Path(tmp))
        except FileNotFoundError as error:(out/'missing-asset.log').write_text(str(error))
        else:raise AssertionError('Missing front end accepted')
        scripts=[p for p in (ROOT/'target/debug/build').rglob('build*') if p.is_file() and os.access(p,os.X_OK) and 'litegrep-desktop' in str(p) and p.name in ('build_script_build','build-script-build','build_script_build.exe','build-script-build.exe')]
        stage=max(scripts,key=lambda p:p.stat().st_mtime)
        missing=subprocess.run([stage],cwd=tmp,capture_output=True)
        assert missing.returncode and b'Missing frontend asset' in missing.stderr
        (out/'missing-asset.log').write_bytes(missing.stdout+missing.stderr)
    from desktop.native import Desktop
    with Desktop(fixture_search=True) as d:
        d.wait("document.querySelectorAll('.match-line').length===10")
        d.screenshot(out/'desktop.png')
        d.js("byId('open-settings').click()");assert d.js("return byId('settings-dialog').open")
    return 'Rust workspace and native WebView loaded'


def rust_test(name,package='litegrep-core'):
    def check(out):
        call(['cargo','test','-p',package,'--locked','--test',name],out,{'LITEGREP_EVIDENCE':str(out),'PYTHON':sys.executable})
        if name=='archives':
            from archive_checks import check as check_archives
            check_archives(out)
            call(['cargo','tree','--locked','-p','litegrep-archive-sys'],out,log='native-build.log')
        if name=='jobs':trace(out)
        if name=='cli':cli_checks(out)
        return name
    return check


def binary():
    return ROOT/'target/release'/('litegrep.exe' if os.name=='nt' else 'litegrep')


def trace(out):
    with tempfile.TemporaryDirectory() as tmp:
        tmp=Path(tmp);source=tmp/'large.log'
        source.write_text(('WARN '+('a'*50)+' ERROR\n')*50000)
        scans={}
        for threads in [1,4]:
            spans=tmp/f'trace-{threads}.jsonl'
            subprocess.run([binary(),'-j',str(threads),'-e','WARN','-e','ERROR',source],env=dict(os.environ,LITEGREP_WORKER_TRACE=str(spans)),stdout=subprocess.DEVNULL,check=True)
            records=[json.loads(line) for line in spans.read_text().splitlines()]
            points=sorted([(r[k],v) for r in records for k,v in [('start_ns',1),('end_ns',-1)]])
            active=peak=0
            for _,dv in points:active+=dv;peak=max(peak,active)
            assert 1<=peak<=threads and (threads==1 or peak>1),(threads,peak)
            scans[threads]={'actualPeak':peak,'samples':records[:256]}
        import gzip
        archives=tmp/'packs';archives.mkdir()
        for n in range(8):
            (archives/f'{n}.gz').write_bytes(gzip.compress((f'{n} unique data\n'*250000).encode(),mtime=0))
        timeline=tmp/'archive.jsonl'
        config=json.loads((ROOT/'qa/fixtures/config/prototype-v1.json').read_text())
        config['settings']['cachePath']=str(tmp/'cold-cache');cfg=tmp/'config.json';save(cfg,config)
        searched=subprocess.run([binary(),'--config',cfg,'-j','4','-e','absent',archives],
                      env=dict(os.environ,LITEGREP_WORKER_TRACE=str(timeline)),stdout=subprocess.DEVNULL)
        assert searched.returncode==1
        records=[json.loads(line) for line in timeline.read_text().splitlines()]
        packs=[row for row in records if row['operation']=='archive'];assert len(packs)==8
        def peak(rows):
            points=sorted((r[k],v) for r in rows for k,v in [('start_ns',1),('end_ns',-1)])
            active=maximum=0
            for _,dv in points:active+=dv;maximum=max(active,maximum)
            return maximum
        assert 1<peak(packs)<=4 and peak(records)<=4
        scans['coldArchives']={'peak':peak(packs),'combinedPeak':peak(records),'intervals':packs}
        save(out/'worker-timeline.json',scans)


def cli_checks(out):
    demo=ROOT/'src-tauri/resources/demo';exe=binary()
    codes={}
    def test(label,args,expected):
        p=call([exe,*args],out,success=False);codes[label]=p.returncode;assert p.returncode==expected,(label,p.stderr)
        return p
    normal=test('demo',['-e','ERROR','-e','WARN','-e','timeout','--',demo],0)
    assert len(normal.stdout.splitlines())==10;(out/'stdout.txt').write_bytes(normal.stdout)
    cfg=test('config',['--config','qa/fixtures/config/prototype-v1.json',demo],0);assert sorted(cfg.stdout.splitlines())==sorted(normal.stdout.splitlines())
    save(out/'config-parity.json',{'matchingRows':len(cfg.stdout.splitlines()),'equal':True})
    test('zero',['unmatched',demo],1);test('regex',['-E','[',demo],2);test('workers',['-j','0','a',demo],2)
    p=test('partial',['ERROR',demo,'no-such-input'],2);assert p.stdout;(out/'stderr.txt').write_bytes(p.stderr)
    if os.name=='posix':
        import time
        with tempfile.TemporaryDirectory() as tmp:
            build_profile('million',tmp)
            proc=subprocess.Popen([exe,'HIT',tmp],stdout=subprocess.DEVNULL);time.sleep(.1);proc.send_signal(signal.SIGINT)
            codes['interrupt']=proc.wait(timeout=5);assert codes['interrupt']==130
    save(out/'exit-codes.json',codes)
