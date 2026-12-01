"""Measure commit/paint, cancellation and resource usage in the actual GTK process tree."""
import os
from pathlib import Path
import threading
import time

from desktop.checks import run_search,write
from fixtures.generate import build_profile


def process_sample(driver):
    # Use the driver's process tree so unrelated desktop sessions are excluded.
    parents={};rss={}
    for status in Path('/proc').glob('[0-9]*/status'):
        try:
            fields=dict(line.split(':',1) for line in status.read_text().splitlines() if ':' in line)
            pid=int(status.parent.name);parents[pid]=int(fields['PPid']);rss[pid]=int(fields.get('VmRSS','0').split()[0])*1024
        except (FileNotFoundError,ProcessLookupError,PermissionError):continue
    descendants={driver};front={driver}
    while front:
        front={p for p,parent in parents.items() if parent in front}-descendants;descendants|=front
    return sum(rss.get(p,0) for p in descendants)


def latency_and_resources(d,path,out):
    d.js("""const original=startSearch;
    window.metrics={};startSearch=(req,demo,handler)=>{
      const m=window.metrics={start:performance.now()};
      return original(req,demo,e=>{
        if(e.kind==='batch'&&!m.commit){
          m.commit=e.sentAtMs-performance.timeOrigin;
          const observer=new MutationObserver(()=>{
            if(!document.querySelector('#file-list button.match-line'))return;
            observer.disconnect(); requestAnimationFrame(()=>{m.paint=performance.now()});
          });
          observer.observe(byId('file-list'),{childList:true,subtree:true});
        }
        if(e.kind==='terminal'){m.end=performance.now();m.summary=e.summary}
        handler(e);
      });
    };""")
    stop=threading.Event();samples=[];disk_samples=[]
    def sample():
        while not stop.is_set():
            samples.append(process_sample(d.driver.pid))
            size=0
            for path in (d.work/'tmp').glob('litegrep-job-*/**/*'):
                try:
                    if path.is_file():size+=path.stat().st_size
                except FileNotFoundError:pass
            disk_samples.append(size)
            stop.wait(.08)
    monitor=threading.Thread(target=sample);monitor.start()
    try:
        run_search(d,path)
        d.wait('window.metrics.paint')
        m=d.js('return metrics')
        d.js("runButton.click();setTimeout(()=>{metrics.cancelRequested=performance.now();runButton.click()},60)")
        d.wait("metrics.summary?.status==='cancelled'")
        cancelled=d.js('return metrics.end-metrics.cancelRequested')
        mixed=build_profile('mixed',d.work/'cache-profile')
        cold_warm=[]
        for threads in [1,4]:
            d.js("const el=byId('worker-limit');el.value=arguments[0];el.dispatchEvent(new Event('input'));el.dispatchEvent(new Event('change'))",threads)
            run_search(d,mixed);cold_warm.append(d.js('return metrics.summary'))
        assert cold_warm[0]['extracted']>0 and cold_warm[1]['extracted']==0 and cold_warm[1]['cacheHits']>0
        disk=sum(f.stat().st_size for f in (d.work/'cache').rglob('*') if f.is_file())
        observed={'commitToPaintMs':m['paint']-m['commit'],'startToPaintMs':m['paint']-m['start'],'searchTotalMs':m['end']-m['start'],
                  'cancelMs':cancelled,'processTreePeakRssBytes':max(samples),'cacheDiskBytes':disk,'peakJobDiskBytes':max(disk_samples),'coldWarm':cold_warm}
        write(out,'latency-and-memory.json',observed)
        return observed
    finally:stop.set();monitor.join()


def keyboard_samples(d):
    d.js("""scrollArea.tabIndex=0;scrollArea.focus({preventScroll:true});
        window.keySamples=[];window.recordInput=e=>{
          if(!e.isTrusted)return;
          const at=performance.now();
          scrollArea.addEventListener('scroll',()=>requestAnimationFrame(()=>keySamples.push(performance.now()-at)),{once:true})
        };scrollArea.addEventListener('keydown',recordInput);""")
    try:
        for i in range(6):
            key='\ue00f' if i%2==0 else '\ue00e'
            d.request(d.session+'/actions',{'actions':[{'type':'key','id':'perf-keyboard','actions':[
                {'type':'keyDown','value':key},{'type':'keyUp','value':key}]}]})
            d.wait(f'keySamples.length==={i+1}',3)
        return d.js('return keySamples')
    finally:d.js("scrollArea.removeEventListener('keydown',recordInput)")
