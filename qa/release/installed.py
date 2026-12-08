"""Exercise the Linux package in a disposable dpkg root using host GTK and WebKit."""
import json
import os
from pathlib import Path
import subprocess
import tempfile
from unittest.mock import patch
from desktop.native import Desktop,ROOT
from desktop.checks import write,run_search
from fixtures.generate import build_profile
from package import build_platform,target_name,digest


def installed(out):
    manifest=build_platform(out.parents[1].name)
    if target_name()!='linux-x64':
        raise RuntimeError('Complete native installation and capture the platform smoke record described in qa/desktop/native-smoke.md')
    with tempfile.TemporaryDirectory() as tmp:
        root=Path(tmp)/'system'
        admin=root/'var/lib/dpkg';(admin/'updates').mkdir(parents=True);(admin/'info').mkdir()
        # Mirror the installed host runtime package records in the isolated database.
        (admin/'status').write_bytes(Path('/var/lib/dpkg/status').read_bytes())
        deb=ROOT/'dist/linux-x64/LiteGrepPlus.deb'
        command=['dpkg','--root='+str(root),'--log='+str(root/'dpkg.log'),'--force-not-root','-i',str(deb)]
        p=subprocess.run(command,text=True,capture_output=True)
        (out/'install.log').write_text(p.stdout+p.stderr);p.check_returncode()
        cli=root/'usr/bin/litegrep'
        with patch.dict(os.environ,LITEGREP_DESKTOP=str(root/'usr/bin/litegrep-desktop')),Desktop(fixture_search=True) as d:
            parity={}
            for name in ['demo','mixed']:
                folder=build_profile(name,Path(tmp)/name)
                terms=['ERROR','WARN','timeout']
                if name=='mixed':
                    for term in ['test','libarchive']:
                        d.js("document.querySelector('[data-add=term]').click();byId('node-input').value=arguments[0];byId('add-form').requestSubmit()",term)
                    terms+=['test','libarchive']
                run_search(d,folder)
                d.js("""window.guiLines=null;(async()=>{
                    const lines=[];
                    for(const group of results.groups){
                        const rows=await invoke('get_rows',{jobId:results.id,sourceId:group.id,firstOrdinal:0,limit:512});
                        for(const row of rows)lines.push(group.path+':'+row.lineNo+':'+row.text);
                    }
                    window.guiLines=lines.sort()
                })()""")
                gui=d.wait('window.guiLines')
                args=[cli,*[arg for term in terms for arg in ['-e',term]],'--',folder]
                stdout=subprocess.check_output(args,text=True,encoding='utf8').splitlines()
                assert sorted(stdout)==gui
                if name=='mixed':
                    assert any('rar4.rar!/test.txt' in s for s in gui)
                    assert any('rar5.rar!/helloworld.txt' in s for s in gui)
                    assert any('outer.zip!/inner.log.gz!/inner.log' in s for s in gui)
                else:assert len(gui)==10
                parity[name]=gui
            write(out,'gui-cli-parity.json',parity)
            d.screenshot(out/'installed.png')
            bad=Path(tmp)/'broken.rar';bad.write_bytes(b'Rar!\x1a\x07\0')
            run_search(d,bad);assert '失败' in d.js('return statusText.textContent')
            cases={}
            for title,args,code in [('invalid-regex',['-E','[',bad],2),('bad-archive',['ERROR',bad],2),('zero',['ABSENT',folder],1)]:
                r=subprocess.run([cli,*args],capture_output=True);assert r.returncode==code
                cases[title]={'exit':r.returncode,'stderr':r.stderr.decode()}
            write(out,'negative-cases.json',cases)
        from desktop import checks
        release=ROOT/'target/release/litegrep-desktop'
        installed_gui=root/'usr/bin/litegrep-desktop'
        assert digest(installed_gui)==digest(release)
        assert digest(cli)==digest(ROOT/'dist/linux-x64/litegrep')
        with patch.dict(os.environ,LITEGREP_DESKTOP=str(installed_gui)):
            for task in ['t11','t12','t13','t14']:
                dest=out/'installed'/task.upper();dest.mkdir(parents=True,exist_ok=True)
                getattr(checks,task)(dest)
        smoke={'binarySha256':digest(installed_gui),'installedInteractionSuites':['T11','T12','T13','T14'],'installation':'dpkg isolated root with host runtime libraries','platform':target_name(),'guiOpened':True,
               'package':manifest['files'],'formats':['ZIP','GZIP','multi-GZIP','TAR.GZ','RAR4','RAR5','ZIP/GZIP']}
        write(out,'native-smoke.json',smoke);return smoke
