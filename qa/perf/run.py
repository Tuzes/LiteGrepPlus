import csv
import json
import math
import os
import platform
import time
from pathlib import Path
from desktop.native import Desktop,ROOT
from desktop.checks import run_search,write
from fixtures.generate import build_profile
from perf.latency import latency_and_resources,keyboard_samples


def p95(values):
    return sorted(values)[max(0,math.ceil(len(values)*.95)-1)]


def benchmark(out):
    limits=json.loads((ROOT/'qa/perf/thresholds.json').read_text())
    measure=(ROOT/'qa/perf/scroll.mjs').read_text()
    scores=[];resources=[]
    with Desktop() as d,(out/'frames.csv').open('w',newline='') as f:
        writer=csv.writer(f);writer.writerow(['profile','wrap','round','frame','intervalMs'])
        env={'os':platform.platform(),'cpu':platform.processor(),'cores':os.cpu_count(),
             'webview':d.js('return navigator.userAgent'),'viewport':d.js('return [innerWidth,innerHeight,devicePixelRatio]'),
             'display':os.environ.get('DISPLAY','Xvfb software display')}
        if Path('/proc/meminfo').exists():
            env['memory']=Path('/proc/meminfo').read_text().splitlines()[0]
            env['cpuModel']=next((v.split(':',1)[-1].strip() for v in Path('/proc/cpuinfo').read_text().splitlines() if v.startswith('model name')),'')
        write(out,'environment.json',env)
        for number,name in enumerate(['million','million-many','million-plus']):
            path=build_profile(name,d.work/name)
            start=time.monotonic()
            run_search(d,path,'HIT' if number==0 else None)
            resources.append({'profile':name,'elapsedMs':round((time.monotonic()-start)*1000),'files':d.js('return results.groups.length'),
                              'rows':d.js('return results.groups.reduce((n,g)=>n+g.rows,0)')})
            if name=='million-plus':
                d.wait("document.querySelector('.file-toggle')");d.js("document.querySelector('.file-toggle').click()")
            for wrap in [True,False]:
                d.js("const el=byId('wrap-lines');el.checked=arguments[0];el.dispatchEvent(new Event('input'))",wrap)
                for rep in range(4):
                    d.js('scrollArea.scrollTop=scrollArea.scrollHeight/2;results.list.schedule()')
                    d.wait("document.querySelector('#file-list .match-line')")
                    d.js(measure);raw=d.wait('window.frameSample',25)
                    if rep==0:continue
                    vals=raw['samples'];writer.writerows((name,wrap,rep,i,v) for i,v in enumerate(vals));f.flush()
                    keys=keyboard_samples(d)
                    scores.append(dict(keyDownToPaintMs=keys,profile=name,wrap=wrap,round=rep,frameP95Ms=p95(vals),
                                       inputP95Ms=p95(keys),maxDom=raw['maxDom'],maxPages=raw['maxPages']))
                    write(out,'thresholds-result.json',{'limits':limits,'rounds':scores,'status':'in-progress'})
            d.js('scrollArea.scrollTop=scrollArea.scrollHeight')
            last=1_000_001 if name=='million-plus' else 10_000 if name=='million-many' else 1_000_000
            d.wait(f"[...document.querySelectorAll('#file-list .line-number')].some(n=>n.textContent==='{last}')")
            d.screenshot(out/'last-row.png')
        latency=latency_and_resources(d,d.work/'million',out)
        write(out,'resources.json',{'searches':resources,'latency':latency})
    failures=[s for s in scores if any(s[k]>limits[k] for k in ['frameP95Ms','inputP95Ms','maxDom','maxPages'])]
    write(out,'thresholds-result.json',{'limits':limits,'rounds':scores,'failedRounds':failures})
    if any(latency[k]>limits[k] for k in ['commitToPaintMs','cancelMs']):raise AssertionError(f'Latency threshold exceeded: {latency}')
    if failures:raise AssertionError(f'{len(failures)} performance rounds exceeded thresholds')
    return resources
