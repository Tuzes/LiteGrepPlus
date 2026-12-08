"""Interaction checks against the same embedded WebView shipped with the app."""
from pathlib import Path
import json
import time
from .native import Desktop,ROOT
from fixtures.generate import build_profile


def write(out,name,value):
    (out/name).write_text(json.dumps(value,ensure_ascii=False,indent=2),encoding='utf8')


def run_search(d,path,term=None):
    if term:
        d.js("byId('add-dialog').open&&byId('add-dialog').close();document.querySelector('[data-add=term]').click();byId('node-input').value=arguments[0];byId('add-form').requestSubmit()",term)
    d.js("scopeInput.value=arguments[0];scopeInput.dispatchEvent(new Event('input'));runButton.click()",str(path))
    d.wait("running===null && results",60)


def t11(out):
    from .extended import interactions
    interactions(out)
    with Desktop(fixture_search=True) as d:
        d.wait("document.querySelectorAll('.match-line').length===10")
        state=d.js("return [...document.querySelectorAll('.node-check')].map(el=>[el.ariaLabel,el.checked,el.indeterminate])")
        d.js("document.querySelector('.node-check').click()")
        assert d.js("return byId('selection-count').textContent")=='已选 4 项'
        d.js("document.querySelector('.node-check').click()")
        assert d.js("return byId('selection-count').textContent")=='已选 1 项'
        write(out,'tree-states.json',state)
        path=d.work/'含;分号 文本.txt';path.write_text('first\ntimeout\n',encoding='utf8')
        from .gestures import native_drop,enter_dialog_path
        other=d.work/'file two.txt';other.touch()
        write(out,'native-drop.json',native_drop(d,[path,other],out))
        # Exercise the same native picker used by the workbench.
        d.js("document.querySelector('[data-pick=file]').click()")
        enter_dialog_path(d,other)
        d.wait("picked?.length===1 && picked[0].endsWith('file two.txt')")
        d.js('setPaths([arguments[0]])',str(path))
        assert d.js('return parsePaths(scopeInput.value)')==[str(path)]
        run_search(d,'"'+str(path)+'"')
        assert d.js("return byId('totals').innerText").replace(' ','').endswith('1处匹配')
        d.js("scopeInput.value='';scopeInput.dispatchEvent(new Event('input'));runButton.click()")
        assert '路径' in d.js("return statusText.textContent")
        write(out,'run-cancel.json',{'input':str(path),'emptyPath':d.js('return statusText.textContent')})


def t12(out):
    with Desktop(fixture_search=True) as d:
        d.js("byId('open-settings').click()")
        def set_control(id,val,checkbox=False):
            d.js("const el=byId(arguments[0]);el[arguments[2]?'checked':'value']=arguments[1];el.dispatchEvent(new Event('input'));el.dispatchEvent(new Event('change'))",id,val,checkbox)
        for id,val,cb in [('theme','dark',False),('font-size',20,False),('highlight-transparency',75,False),('wrap-lines',False,True),('show-lines',False,True)]:
            set_control(id,val,cb)
        d.wait("document.querySelector('.match-line') && getComputedStyle(document.querySelector('.match-line')).fontSize==='20px'")
        d.screenshot(out/'settings-dark.png')
        actual=d.js("return {settings:{...settings},theme:document.documentElement.dataset.theme,font:getComputedStyle(document.querySelector('.match-line')).fontSize,classes:document.body.className}")
        assert actual['theme']=='dark' and actual['font']=='20px' and 'no-wrap' in actual['classes'] and 'no-line-numbers' in actual['classes']
        write(out,'display.json',actual)
        set_control('worker-limit',0)
        assert d.js('return settings.maxThreads')==4
        write(out,'invalid-values.json',{'rejected':0,'feedback':d.js('return feedback.textContent')})
        d.wait("saved.includes('fontSizePx')")
        d.js("window.readConfigDone=false;invoke('load_config').then(v=>{window.loadedConfig=v;window.readConfigDone=true})")
        d.wait('window.readConfigDone')
        persisted=d.js('return window.loadedConfig')
        assert persisted['settings']==actual['settings']
        write(out,'persistence.json',persisted)
        from .gestures import enter_dialog_path
        dest=d.work/'exported.json'
        d.js("byId('export-json').click()");enter_dialog_path(d,dest)
        assert json.loads(dest.read_text())==persisted
        set_control('theme','light',False)
        d.js("byId('import-json').click()");enter_dialog_path(d,dest)
        d.wait("settings.theme==='dark'")
        assert d.js('return snapshot()')==persisted
        write(out,'import-export.json',{'export':persisted,'restored':d.js('return snapshot()')})
        dest.write_text('{bad json')
        d.js("byId('import-json').click()");enter_dialog_path(d,dest)
        d.wait("feedback.textContent.includes('无效')")
        assert d.js('return snapshot()')==persisted

    import tempfile
    with tempfile.TemporaryDirectory() as temp:
        profile=Path(temp)
        paths=[str(profile/'含;分号 文件.txt'),str(profile/'目录')]
        with Desktop(profile,fixture_search=True) as first:
            first.js("const theme=byId('theme');theme.value='dark';theme.dispatchEvent(new Event('input'));theme.dispatchEvent(new Event('change'));document.querySelector('.node-check').click()")
            first.wait("saved && JSON.parse(saved).settings.theme==='dark'")
            before=first.js('return snapshot()')
            first.js('setPaths(arguments[0])',paths)
            displayed=first.js('return scopeInput.value')
            first.request(first.session+'/execute/async',{'script':'scopeWrites.then(arguments[arguments.length-1])','args':[]})
        with Desktop(profile) as restarted:
            after=restarted.js('return snapshot()');assert before==after
            assert restarted.js('return [scopeInput.value,picked]')==[displayed,paths]
            restarted.request(restarted.session+'/window/rect',{'width':640,'height':800})
            restarted.wait("document.querySelector('.sidebar').getBoundingClientRect().top<document.querySelector('#results-panel').getBoundingClientRect().top")
            restarted.screenshot(out/'native-narrow.png')
            write(out,'restart.json',{'keywords':after['keywords'],'theme':after['settings']['theme'],'width':restarted.js('return innerWidth')})


def t13(out):
    with Desktop(fixture_search=True) as d:
        d.wait("document.querySelectorAll('#file-list .match-line').length===10")
        assert d.js("return [...document.querySelectorAll('.file-toggle .file-name')].map(el=>el.textContent)") == ['logging.yml','app.log','worker.log']
        counts=d.js("return {files:results.groups.length,rows:results.groups.reduce((n,g)=>n+g.rows,0),hits:results.groups.reduce((n,g)=>n+g.hits,0)}")
        assert counts=={'files':3,'rows':10,'hits':12};write(out,'counts.json',counts)
        boundaries=[]
        for name,expected in [('million',1_000_000),('million-plus',1_000_001)]:
            path=build_profile(name,d.work/name)
            run_search(d,path,'HIT' if name=='million' else None)
            assert d.js('return results.groups[0].rows')==expected
            open_=d.js('return results.groups[0].open')
            assert open_==(name=='million')
            if not open_:
                d.wait("document.querySelector('.file-toggle')")
                d.screenshot(out/'over-limit.png')
                d.js("document.querySelector('.file-toggle').click()")
            d.js("results.list.renderWindow();scrollArea.scrollTop=scrollArea.scrollHeight")
            d.wait(f"[...document.querySelectorAll('.line-number')].some(e=>e.textContent==='{expected}')")
            nodes=d.js("return document.querySelectorAll('.virtual-entry').length")
            assert nodes<=200;boundaries.append(dict(rows=expected,defaultExpanded=open_,lastLine=expected,dom=nodes))
        write(out,'collapse-boundary.json',boundaries)
        physical=d.js("return {viewport:scrollArea.clientWidth,height:scrollArea.scrollHeight,top:scrollArea.scrollTop}")
        long_text='🙂字'*18000+' WARN suffix'
        long_file=d.work/'long.txt';long_file.write_text(long_text+'\n',encoding='utf8')
        d.js("const c=byId('wrap-lines');c.checked=false;c.dispatchEvent(new Event('input'))")
        run_search(d,long_file)
        d.wait("document.querySelector('#file-list .match-line .line-text')?.textContent.endsWith('suffix')")
        assert d.js("return document.querySelector('#file-list .match-line .line-text').textContent")==long_text
        assert d.js("return document.querySelector('#file-list .match-line mark').textContent")=='WARN'
        d.js('scrollArea.scrollLeft=scrollArea.scrollWidth')
        d.wait('scrollArea.scrollLeft>0')
        physical['unwrapped']=d.js('return {width:scrollArea.scrollWidth,left:scrollArea.scrollLeft}')
        assert physical['unwrapped']['width']>physical['viewport']
        write(out,'scroll-and-width.json',physical)


def t14(out):
    with Desktop(fixture_search=True) as d:
        def open_line(n):
            selector=f"[...document.querySelectorAll('#file-list .match-line')].find(e=>e.querySelector('.line-number').textContent==='{n}')"
            d.wait(selector)
            d.js(selector+".dispatchEvent(new MouseEvent('dblclick'))")
            d.wait("sourceView!==null && !!document.querySelector('.source-lines .is-marked')")
        open_line(118)
        context=d.js("return [...document.querySelectorAll('#source-lines .match-line')].map(e=>[Number(e.firstChild.textContent),e.lastChild.textContent]).filter(x=>x[0]>=117&&x[0]<=119).sort((a,b)=>a[0]-b[0])")
        expected=(ROOT/'src-tauri/resources/demo/logs/app.log').read_text().splitlines()[116:119]
        assert [x[1] for x in context]==expected;write(out,'context-diff.json',context)
        d.js("byId('return-to-results').click()")
        d.wait("document.activeElement?.firstChild?.textContent==='118'")
        write(out,'restore-focus.json',d.js("return {line:document.activeElement.firstChild.textContent,top:scrollArea.scrollTop,left:scrollArea.scrollLeft}"))
        path=build_profile('mixed',d.work/'mixed')/'outer.zip'
        run_search(d,path);open_line(2);d.screenshot(out/'archive-source.png');d.js("byId('return-to-results').click()")
        path=d.work/'source.txt';path.write_text('WARN\n');run_search(d,path)
        d.wait("document.querySelector('#file-list .match-line')")
        path.write_text('改写文件\n')
        d.js("document.querySelector('#file-list .match-line').click()");d.wait("statusText.textContent.includes('改变')")
        write(out,'source-changed.json',{'error':d.js('return statusText.textContent')})
        encoded=build_profile('mixed',d.work/'encoding')/'utf-16be'
        run_search(d,encoded);open_line(2)
        assert d.js("return document.querySelector('#source-lines .is-marked .line-text').textContent")=='命中 ERROR HIT'
        d.js("byId('return-to-results').click()")
        million=build_profile('million',d.work/'million')
        run_search(d,million,'HIT');d.js("results.list.renderWindow();scrollArea.scrollTop=scrollArea.scrollHeight")
        d.wait("[...document.querySelectorAll('#file-list .match-line')].some(e=>e.firstChild.textContent==='1000000')")
        d.js("[...document.querySelectorAll('#file-list .match-line')].find(e=>e.firstChild.textContent==='1000000').focus({preventScroll:true})")
        d.request(d.session+'/actions',{'actions':[{'type':'key','id':'source-open','actions':[{'type':'keyDown','value':'\ue007'},{'type':'keyUp','value':'\ue007'}]}]})
        d.wait("document.querySelector('#source-lines .is-marked')?.firstChild.textContent==='1000000'")
        assert d.js("return document.querySelector('#source-lines .is-marked .line-text').textContent")=='1000000 HIT'
        d.js("byId('return-to-results').click()")
        d.wait("document.activeElement?.firstChild?.textContent==='1000000'")
        write(out,'encoding-and-last-line.json',{'utf16Line':2,'sourceLine':1000000,'restoredFocus':1000000})
