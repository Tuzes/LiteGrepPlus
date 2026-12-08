"""Additional end-to-end rejection, recovery and native gesture cases."""
from pathlib import Path
import json
import subprocess
import time
from .checks import run_search,write
from .gestures import xdo
from .native import Desktop


def interactions(out):
    with Desktop(fixture_search=True) as d:
        d.wait("document.querySelectorAll('#file-list .match-line').length===10")
        def drag(src,dst,root=False):
            def center(selector):
                return d.js("const r=document.querySelector(arguments[0]).getBoundingClientRect();return [Math.round(r.x+r.width/2),Math.round(r.y+r.height/2)]",selector)
            a,b=center(src)
            xdo(d,'mousemove',a,b,'mousedown',1)
            try:
                xdo(d,'mousemove',a+8,b+3)
                x,y=center(dst);xdo(d,'mousemove',x,y);time.sleep(.1)
            finally:xdo(d,'mouseup',1)
        def node_id(name):
            return d.js("return [...tree.querySelectorAll('.node-name')].find(el=>el.title===arguments[0]).closest('.tree-row').dataset.id",name)
        error,network=map(node_id,('ERROR','网络'))
        drag(f'[data-id="{error}"] .drag-handle',f'[data-id="{network}"]')
        d.wait(f"locate('{error}').parent?.id==='{network}'")
        drag(f'[data-id="{network}"] .drag-handle',f'[data-id="{error}"]')
        assert d.js("return locate(arguments[0]).parent.name",network)=='运行诊断'
        drag(f'[data-id="{error}"] .drag-handle','#drop-root')
        d.wait(f"locate('{error}').parent===null")
        write(out,'pointer-moves.json',{'intoGroup':True,'rejectedDescendant':True,'topLevel':True})
        # Preserve the visible source through repeated cancelled jobs.
        d.js("[...document.querySelectorAll('#file-list .match-line')].find(e=>e.firstChild.textContent==='118').click()")
        d.wait("!!sourceView")
        path=d.work/'many.txt';path.write_bytes(b'ERROR testing\n'*1_000_000)
        for _ in range(3):
            d.js("setPaths([arguments[0]]);runButton.click();runButton.click()",str(path))
            d.wait("!running&&statusText.textContent.includes('取消')")
            assert d.js('return !!sourceView')
        d.js("byId('return-to-results').click()")
        d.wait("document.activeElement?.firstChild?.textContent==='118'")
        d.js("document.activeElement.click()");d.wait("!!sourceView")
        write(out,'cancel-source-retained.json',{'cancelledJobs':3,'openedOriginalAgain':True})
