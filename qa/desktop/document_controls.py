"""Linux release smoke test for document previews, the system opener and plugin settings."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time
import zipfile
from .checks import run_search
from .gestures import enter_dialog_path
from .native import Desktop, ROOT

sys.path.insert(0, str(ROOT/'plugins/office-search/qa'))
from verify import ATTR


def documents(work):
    word = ['交付验收纪要', '会议主题：桌面搜索功能联调', '测试范围包含正文、表格和压缩包。',
            '待复核：确认归档成员的原始文件名。', '负责人：测试组', '下一步：完成回归后发布。']
    slides = [['交付范围', '文档搜索与文本预览'], ['本周验收', '待复核：归档内文档的打开方式。', '负责人：桌面组'],
              ['后续安排', '汇总平台兼容性测试结果']]
    def paragraphs(lines):
        return ''.join('<text:p>'+line+'</text:p>' for line in lines)
    pages = ''.join(f'<draw:page draw:name="Slide{i}"><draw:frame svg:x="1cm" svg:y="1cm" svg:width="18cm" svg:height="8cm"><draw:text-box>{paragraphs(lines)}</draw:text-box></draw:frame></draw:page>'
                    for i, lines in enumerate(slides,1))
    for name, ext, kind, body, formats in [
        ('交付验收纪要','odt','text',paragraphs(word),['docx:Office Open XML Text']),
        ('项目验收汇报','odp','presentation',pages,['pptx:Impress MS PowerPoint 2007 XML','pdf'])]:
        src = work/(name+'.'+ext)
        mime = 'application/vnd.oasis.opendocument.'+kind
        with zipfile.ZipFile(src,'w') as z:
            z.writestr('mimetype',mime)
            z.writestr('content.xml',f'<office:document-content {ATTR} office:version="1.2"><office:body><office:{kind}>{body}</office:{kind}></office:body></office:document-content>')
            z.writestr('META-INF/manifest.xml',f'<manifest:manifest xmlns:manifest="urn:oasis:names:tc:opendocument:xmlns:manifest:1.0"><manifest:file-entry manifest:full-path="/" manifest:media-type="{mime}"/><manifest:file-entry manifest:full-path="content.xml" manifest:media-type="text/xml"/></manifest:manifest>')
        for fmt in formats:
            subprocess.run([os.environ.get('LITEGREP_SOFFICE','soffice'),'-env:UserInstallation='+(work/'lo').as_uri(),
                            '--headless','--convert-to',fmt,'--outdir',str(work),str(src)],check=True,stdout=subprocess.DEVNULL)


def select_match(d, title):
    d.wait("document.querySelector('#file-list .match-line mark')")
    x,y = d.js("const r=document.querySelector('#file-list .match-line').getBoundingClientRect();return [r.x+r.width/2,r.y+r.height/2].map(Math.round)")
    actions = [{'type':'pointerMove','x':x,'y':y,'duration':0}]
    for _ in range(2):
        actions.extend([{'type':'pointerDown','button':0},{'type':'pointerUp','button':0}])
    d.request(d.session+'/actions',{'actions':[{'type':'pointer','id':'mouse','parameters':{'pointerType':'mouse'},'actions':actions}]})
    d.wait("document.querySelector('#source-lines .is-marked mark')")
    actual = d.js("return byId('source-location').textContent")
    assert title in actual, actual


def capture(d, path):
    # WebKitWebDriver can capture the previous compositor frame immediately after a DOM update.
    d.js("window.captureReady=false;requestAnimationFrame(()=>requestAnimationFrame(()=>window.captureReady=true))")
    d.wait("window.captureReady")
    time.sleep(.35)
    d.screenshot(path)


def main(work, out):
    documents(work)
    profile = work/'profile'
    mime='application/vnd.openxmlformats-officedocument.wordprocessingml.document'
    appdir=profile/'data/applications'
    appdir.mkdir(parents=True)
    (profile/'config').mkdir()
    # Use the real xdg-open with a test MIME handler in the isolated desktop profile.
    receiver=work/'viewer'
    receiver.write_text('#!/bin/sh\nprintf "%s" "$1" > "'+str(work/'opened')+'"\n')
    receiver.chmod(0o755)
    (appdir/'testviewer.desktop').write_text(f'[Desktop Entry]\nType=Application\nName=Test Viewer\nExec={receiver} %f\nMimeType={mime};\n')
    (profile/'config/mimeapps.list').write_text(f'[Default Applications]\n{mime}=testviewer.desktop;\n')
    with Desktop(profile) as d:
        word=work/'交付验收纪要.docx'
        for ext,path,title in [('word',word,'第 4 段'),('ppt',work/'项目验收汇报.pptx','第 2 张幻灯片'),('pdf',work/'项目验收汇报.pdf','第 2 页')]:
            run_search(d,path,'待复核' if ext=='word' else None)
            d.wait("document.querySelector('#file-list .match-line mark')")
            capture(d,out/(ext+'-results.png'))
            select_match(d,title)
            capture(d,out/(ext+'-preview.png'))
            if ext=='word':
                d.js("byId('open-external').click()")
                for _ in range(80):
                    if (work/'opened').exists():break
                    time.sleep(.1)
                assert Path((work/'opened').read_text()) == word
            d.js("byId('return-to-results').click()")
        archives=work/'纪要归档.zip'
        with zipfile.ZipFile(archives,'w') as z:z.write(word,'资料/'+word.name)
        run_search(d,archives)
        select_match(d,'第 4 段')
        (work/'opened').unlink()
        d.js("byId('open-external').click()")
        for _ in range(80):
            if (work/'opened').exists():break
            time.sleep(.1)
        copy=Path((work/'opened').read_text())
        assert copy.name==word.name and copy.read_bytes()==word.read_bytes() and copy!=word
        d.js("byId('return-to-results').click();byId('open-settings').click();byId('manage-plugins').click()")
        d.wait("byId('plugin-list').querySelector('input')?.checked")
        d.js("byId('plugin-list').querySelector('input').click()")
        d.wait("pluginMessage.textContent.includes('已保存')")
        d.js("pluginDialog.close();settingsDialog.close()")
        run_search(d,word)
        assert d.js('return results.groups.length')==0
        d.js("byId('open-settings').click();byId('manage-plugins').click()")
        d.wait("byId('plugin-list').querySelector('input')?.checked===false")
        d.js("byId('plugin-list').querySelector('input').click();byId('show-add-plugin').click()")
        capture(d,out/'add-plugin.png')
        manifest=work/'plugin.json'
        manifest.write_text(json.dumps(dict(version=1,id='meeting',name='会议事项读取器',extensions=['agenda'],executable='reader')))
        entry=work/'reader'
        entry.write_text('#!/usr/bin/env python3\nimport json,sys\nfrom pathlib import Path\np=Path(sys.argv[1]); row=json.loads(p.read_text()); Path(sys.argv[3]).write_text(json.dumps({"location":row["section"],"text":row["note"]})+"\\n")\n')
        entry.chmod(0o755)
        d.js("byId('pick-plugin').click()")
        enter_dialog_path(d,manifest)
        d.wait("!installDialog.open && byId('plugin-list').innerText.includes('会议事项读取器')")
        capture(d,out/'manage-plugins.png')
    with Desktop(profile) as d:
        item=work/'交付.agenda'
        item.write_text(json.dumps(dict(section='议题 3',note='待复核：附件。'),ensure_ascii=False))
        run_search(d,item)
        select_match(d,'议题 3')
        d.js("byId('return-to-results').click();byId('open-settings').click();byId('manage-plugins').click()")
        d.wait("byId('plugin-list').querySelector('button')")
        d.js("byId('plugin-list').querySelector('button').click()")
        d.wait("!byId('plugin-list').innerText.includes('会议事项读取器')")
    print('Passed: DOCX, PDF, PPTX previews; system file and ZIP member opening; toggle, add, restart, search, remove.')


if __name__=='__main__':
    with tempfile.TemporaryDirectory(prefix='litegrep-preview-') as tmp:
        main(Path(tmp),ROOT/'artifacts/qa/officesearch/screenshots')
