"""Audit all 16 task reports, evidence, platform packages and raw performance gates."""
import argparse
import csv
import hashlib
import json
import math
import re
import sys
from pathlib import Path

ROOT=Path(__file__).resolve().parents[2]
sys.path.insert(0,str(ROOT/'qa'))
from candidate import candidate_id
PLATFORMS=('linux-x64','windows-x64','macos-arm64')


def read(path):
    return json.loads(path.read_text(encoding='utf8'))


def verify_release(run, required=None, evidence_root=None):
    base=(evidence_root or ROOT/'artifacts/qa')/run
    plan=(ROOT/'docs/跨平台文本搜索器实施计划.md').read_text(encoding='utf8')
    verdict={};candidate=candidate_id()
    for platform in PLATFORMS:
        folder=base/platform;missing=[];failed=[]
        for n in range(1,17):
            task=f'T{n:02}';qa=folder/task/'qa.json'
            if not qa.is_file():missing.append(task+'/qa.json');continue
            record=read(qa)
            if record.get('status')!='passed':failed.append(task)
            if record.get('candidate')!=candidate:missing.append(task+' current candidate')
            for file,sha in record.get('evidence',{}).items():
                path=folder/task/file
                if not path.is_file() or hashlib.sha256(path.read_bytes()).hexdigest()!=sha:failed.append(task+'/'+file+' integrity')
            for name in sorted(set(re.findall(r'`E/('+task+r'/[^`]+)`',plan))):
                file=folder/name
                if not file.is_file() or file.stat().st_size==0:missing.append(name)
        manifest=folder/'T16/package-manifest.json'
        if manifest.is_file():
            m=read(manifest);files=m.get('files',{})
            ext={'linux-x64':'deb','windows-x64':'msi','macos-arm64':'dmg'}[platform]
            for filename in ['LiteGrepPlus.'+ext,'litegrep'+('.exe' if ext=='msi' else '')]:
                rel='dist/'+platform+'/'+filename;path=ROOT/rel
                if not path.is_file():missing.append(rel)
                elif hashlib.sha256(path.read_bytes()).hexdigest()!=files.get(rel):failed.append(rel+' SHA-256')
        parity=folder/'T16/gui-cli-parity.json'
        if parity.exists():
            rows=read(parity);mixed=rows.get('mixed',[])
            if len(rows.get('demo',[]))!=10 or any(not any(fmt in r for r in mixed) for fmt in ['rar4.rar!/test.txt','rar5.rar!/helloworld.txt','outer.zip!/inner.log.gz!/inner.log']):failed.append('T16 RAR/demo native parity')
        perf=folder/'T15/thresholds-result.json';frames=folder/'T15/frames.csv'
        if perf.is_file() and frames.is_file():
            score=read(perf);by_case={}
            with frames.open() as source:
                for row in csv.DictReader(source):
                    key=(row['profile'],row['wrap'],row['round']);by_case.setdefault(key,[]).append(float(row['intervalMs']))
            limits=read(ROOT/'qa/perf/thresholds.json')
            for profile in ['million','million-plus','million-many']:
                for wrap in ['True','False']:
                    for rep in ['1','2','3']:
                        key=(profile,wrap,rep);raw=by_case.get(key,[])
                        if not raw or sum(raw)<9900:missing.append('T15 10-second raw frames '+str(key));continue
                        if sorted(raw)[math.ceil(.95*len(raw))-1]>limits['frameP95Ms']:failed.append('T15 p95 '+str(key))
            if any(round_[k]>limits[k] for round_ in score.get('rounds',[]) for k in ['inputP95Ms','maxDom','maxPages']):failed.append('T15 resource or input threshold')
        latency=folder/'T15/latency-and-memory.json'
        if not latency.exists():missing.append('T15/latency-and-memory.json')
        else:
            actual=read(latency);limits=read(ROOT/'qa/perf/thresholds.json')
            for key in ['commitToPaintMs','cancelMs']:
                if key not in actual or actual[key]>limits[key]:failed.append('T15 '+key)
        features=[]
        for row in re.findall(r'^\| (\d\d [^|]+) \| [^|]+ \| ([^|]+) \| ([^|]+) \|',plan,re.M):
            label,tasks,evidence=row
            deps=re.findall(r'T\d\d',tasks)
            refs=re.findall(r'`E/([^`]+)`',evidence)
            problems=[item for item in missing+failed if any(item.startswith(t) for t in deps)]
            features.append({'feature':label.strip(),'tasks':deps,'evidence':refs,'passed':not problems})
        if len(features)!=19:failed.append('19 feature mappings')
        verdict[platform]={'features':features,'missing':missing,'failed':failed,'status':'failed' if failed else 'pending' if missing else 'passed'}
    required=tuple(required or PLATFORMS)
    passed=all(verdict[name]['status']=='passed' for name in required)
    dest=base/'final';dest.mkdir(parents=True,exist_ok=True)
    (dest/'acceptance.json').write_text(json.dumps({'candidate':candidate,'requiredPlatforms':required,'accepted':passed,'platforms':verdict},ensure_ascii=False,indent=2)+'\n')
    report=['# LiteGrep+ 发行验收','',f'运行 {run}。本次交付验收范围为 '+', '.join(required)+'。'+('已通过。' if passed else '尚未通过。'),'']
    for name,v in verdict.items():
        report+=[f'## {name}','',f'状态 `{v["status"]}`。缺少 {len(v["missing"])} 项，失败 {len(v["failed"])} 项。','']
        if name in required:
            report.extend('- '+x for x in v['failed']+v['missing'])
            if not v['failed'] and not v['missing']:
                report+=['| 功能 | 证据 |','| --- | --- |']
                report.extend('| '+f['feature']+' | '+'、'.join(f'[{ref}](../{name}/{ref})' for ref in f['evidence'])+' |' for f in v['features'])
        else: report.append('尚无本机完整验收记录，本次交付按用户指定范围仅验 Linux。' if required==('linux-x64',) else '本次未纳入验收范围。')
        if name in required and v['status']=='passed':
            p=base/name/'T15';score=read(p/'thresholds-result.json')['rounds'];lat=read(p/'latency-and-memory.json')
            report+=['',f'发布构建实测 {len(score)} 轮。各轮帧间隔 P95 的最大值为 {max(s["frameP95Ms"] for s in score):.1f} ms，按键至可见反馈 P95 的最大值为 {max(s["inputP95Ms"] for s in score):.1f} ms。首批提交至首屏显示为 {lat["commitToPaintMs"]:.1f} ms，取消至终态为 {lat["cancelMs"]:.1f} ms。', '']
            manifest=read(base/name/'T16/package-manifest.json')
            for file,sha in manifest['files'].items():report.append(f'- [{Path(file).name}](../../../../{file}) · SHA-256 `{sha}`')
        report+=['',f'在 {name} 环境复验可运行 `python qa/run.py --run {run} --task all`。','']
    (dest/'验收报告.md').write_text('\n'.join(report),encoding='utf8')
    return passed


if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--run',required=True);p.add_argument('--platform',choices=PLATFORMS,action='append');args=p.parse_args()
    raise SystemExit(0 if verify_release(args.run,args.platform) else 1)
