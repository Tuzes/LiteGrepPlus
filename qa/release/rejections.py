"""Check the release auditor against altered copies of otherwise passing evidence."""
import argparse
import csv
import json
from pathlib import Path
import shutil
import tempfile
from verify import ROOT,verify_release


def exercise(run,platform):
    base=ROOT/'artifacts/qa'/run
    with tempfile.TemporaryDirectory() as tmp:
        clone=Path(tmp)/run
        shutil.copytree(base/platform,clone/platform)
        assert verify_release(run,[platform],Path(tmp))
        assert not verify_release(run,None,Path(tmp))
        record={'absentPlatform':True}
        parity=clone/platform/'T16/gui-cli-parity.json';original=parity.read_bytes()
        data=json.loads(original);data['mixed']=[line for line in data['mixed'] if 'rar5.rar' not in line]
        parity.write_text(json.dumps(data))
        assert not verify_release(run,[platform],Path(tmp))
        failed=json.loads((clone/'final/acceptance.json').read_text())['platforms'][platform]['failed']
        assert 'T16 RAR/demo native parity' in failed;record['missingRar']=failed
        parity.write_bytes(original)
        frames=clone/platform/'T15/frames.csv'
        with frames.open() as f:rows=list(csv.DictReader(f))
        key=['million','True','1']
        for row in rows:
            if [row['profile'],row['wrap'],row['round']]==key:row['intervalMs']='80'
        with frames.open('w',newline='') as f:
            writer=csv.DictWriter(f,fieldnames=rows[0]);writer.writeheader();writer.writerows(rows)
        assert not verify_release(run,[platform],Path(tmp))
        failed=json.loads((clone/'final/acceptance.json').read_text())['platforms'][platform]['failed']
        assert any('T15 p95' in s and 'million' in s for s in failed);record['slowRound']=failed
    (base/'final/rejection-tests.json').write_text(json.dumps(record,ensure_ascii=False,indent=2)+'\n')


if __name__=='__main__':
    parser=argparse.ArgumentParser(description=__doc__);parser.add_argument('--run',default='rc1');parser.add_argument('--platform',default='linux-x64')
    args=parser.parse_args();exercise(args.run,args.platform)
