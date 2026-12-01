"""Independently constructed fixtures exercised through the public CLI."""
import io
import json
import os
from pathlib import Path
import subprocess
import tempfile
import zipfile
from backend import binary,save


def as_zip(files):
    data=io.BytesIO()
    with zipfile.ZipFile(data,'w',compression=zipfile.ZIP_DEFLATED) as archive:
        for name,content in files:archive.writestr(name,content)
    return data.getvalue()


def check(out):
    with tempfile.TemporaryDirectory() as tmp:
        work=Path(tmp);cache=work/'cache';results={}
        cfg=json.loads((Path(__file__).parent/'fixtures/config/prototype-v1.json').read_text())
        cfg['settings']['cachePath']=str(cache);config=work/'cfg.json';config.write_text(json.dumps(cfg))
        def scan(archive):
            res=subprocess.run([binary(),'--config',config,'-e','ERROR','--',archive],capture_output=True)
            return res.returncode,res.stdout.decode(),res.stderr.decode()
        origin=b'inner ERROR\n'
        for _ in range(17):origin=as_zip([('more.zip',origin)])
        layered=work/'layers.zip';layered.write_bytes(as_zip([('nest.zip',origin),('ok.txt','ok ERROR')]))
        code,stdout,stderr=scan(layered)
        assert code==2 and 'ok.txt:1:ok ERROR' in stdout and '超限' in stderr
        results['depth']={'code':code,'error':stderr,'kept':stdout}
        link=zipfile.ZipInfo('link.txt');link.create_system=3;link.external_attr=0o120777<<16
        odd=work/'odd.zip';odd.write_bytes(as_zip([('../outside.txt','ERROR'),(link,'ERROR'),('real.txt','ERROR')]))
        code,stdout,stderr=scan(odd);assert code==0 and stdout.count('ERROR')==1 and 'real.txt' in stdout and not (work/'outside.txt').exists()
        results['pathsAndSymlinks']={'code':code,'kept':stdout}
        if os.name=='posix':
            (work/'private.log').write_text('ERROR')
            subprocess.run(['zip','-q','-P','fixture-password','encrypted.zip','private.log'],cwd=work,check=True)
            code,stdout,stderr=scan(work/'encrypted.zip');assert code==2 and not stdout
            results['encrypted']={'code':code,'diagnostic':stderr}
        save(out/'nested-limits-and-links.json',results)
