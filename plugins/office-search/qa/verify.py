"""Generate genuine Office binaries and exercise the release CLI and Linux WebView."""
import argparse
from io import BytesIO
from PIL import Image, ImageDraw
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import zipfile

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / 'qa'))
from desktop.checks import run_search
from desktop.native import Desktop

NS = {k: f'urn:oasis:names:tc:opendocument:xmlns:{v}:1.0' for k, v in
      [('office','office'), ('text','text'), ('table','table'), ('draw','drawing'), ('svg','svg-compatible')]}
ATTR = ' '.join(f'xmlns:{k}="{v}"' for k, v in NS.items())


def create_office(work):
    slide = lambda t: (f'<draw:page draw:name="{t}"><draw:frame svg:width="8cm" svg:height="2cm">'
                       f'<draw:text-box><text:p>{t}</text:p></draw:text-box></draw:frame></draw:page>')
    image = Image.new("RGB",(180,40),"white")
    ImageDraw.Draw(image).text((5,8),"IMAGEONLY",fill="black")
    image.save(work/'scan.pdf', 'PDF')
    bitmap = BytesIO()
    image.save(bitmap, 'PNG')
    frame = '<draw:frame svg:width="4cm" svg:height="1cm"><draw:image xmlns:xlink="http://www.w3.org/1999/xlink" xlink:href="Pictures/scan.png" xlink:type="simple"/></draw:frame>'
    samples = [
        ('text', 'text', 'fodt', '<text:p>before</text:p><text:p>office NEEDLE word</text:p><text:p>' + frame + '</text:p>',
         ['doc:MS Word 97', 'docx:Office Open XML Text']),
        ('spreadsheet', 'spreadsheet', 'fods', '<table:table table:name="Budget"><table:table-row table:number-rows-repeated="6"><table:table-cell/></table:table-row><table:table-row>' +
         ''.join(f'<table:table-cell office:value-type="string"><text:p>{s}</text:p></table:table-cell>' for s in ('left','NEEDLE','right')) +
         '</table:table-row></table:table>', ['xls:MS Excel 97','xlsx:Calc MS Excel 2007 XML']),
        ('presentation', 'presentation', 'fodp', slide('before') + slide('NEEDLE slide'),
         ['ppt:MS PowerPoint 97','pptx:Impress MS PowerPoint 2007 XML']),
    ]
    for mime, body, ext, content, formats in samples:
        src = work / ('sample.o' + ext[2:])
        media = 'application/vnd.oasis.opendocument.' + mime
        with zipfile.ZipFile(src, 'w') as odf:
            odf.writestr('mimetype', media)
            odf.writestr('content.xml', f'<office:document-content {ATTR} office:version="1.2"><office:body><office:{body}>{content}</office:{body}></office:body></office:document-content>')
            odf.writestr('Pictures/scan.png', bitmap.getvalue())
            odf.writestr('META-INF/manifest.xml', f'<manifest:manifest xmlns:manifest="urn:oasis:names:tc:opendocument:xmlns:manifest:1.0" manifest:version="1.2"><manifest:file-entry manifest:full-path="/" manifest:media-type="{media}"/><manifest:file-entry manifest:full-path="content.xml" manifest:media-type="text/xml"/><manifest:file-entry manifest:full-path="Pictures/scan.png" manifest:media-type="image/png"/></manifest:manifest>')
        for fmt in formats:
            subprocess.run([os.getenv('LITEGREP_SOFFICE','soffice'), '-env:UserInstallation='+(work/'profile').as_uri(),
                            '--headless','--convert-to',fmt,'--outdir',str(work),str(src)], check=True, capture_output=True)
            assert (work / ('sample.'+fmt.split(':')[0])).is_file(), fmt


def create_pdf(path):
    # Two pages with selectable text, using only the standard PDF base font.
    objects = [b'<< /Type /Catalog /Pages 2 0 R >>', b'<< /Type /Pages /Kids [3 0 R 5 0 R] /Count 2 >>']
    for i, label in enumerate(['before', 'NEEDLE pdf']):
        objects.append(f'<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Resources << /Font << /F1 7 0 R >> >> /Contents {4+i*2} 0 R >>'.encode())
        stream = f'BT /F1 16 Tf 20 330 Td ({label}) Tj ET'.encode()
        objects.append(f'<< /Length {len(stream)} >>\nstream\n'.encode()+stream+b'\nendstream')
    objects.append(b'<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>')
    data = bytearray(b'%PDF-1.4\n')
    offsets = []
    for i, obj in enumerate(objects,1):
        offsets.append(len(data))
        data.extend(f'{i} 0 obj\n'.encode()+obj+b'\nendobj\n')
    start = len(data)
    data.extend(f'xref\n0 8\n0000000000 65535 f \n'.encode())
    for offset in offsets:
        data.extend(f'{offset:010} 00000 n \n'.encode())
    data.extend(f'trailer\n<< /Size 8 /Root 1 0 R >>\nstartxref\n{start}\n%%EOF'.encode())
    path.write_bytes(data)


def verify(work, desktop):
    create_office(work)
    create_pdf(work/'sample.pdf')
    cli = str(ROOT/'target/release/litegrep')
    expected = {
        'doc': ('第 2 段', 'office NEEDLE word'), 'xls': ('Budget · 第 7 行', 'left\tNEEDLE\tright'),
        'ppt': ('第 2 张幻灯片', 'NEEDLE slide'), 'pdf': ('第 2 页', 'NEEDLE pdf')
    }
    expected.update({key+'x': expected[key] for key in ('doc','xls','ppt')})
    proof = {}
    for ext, (loc, text) in expected.items():
        path = work / ('sample.'+ext)
        result = subprocess.run([cli,'NEEDLE',path], capture_output=True, text=True)
        assert result.returncode == 0 and loc in result.stdout and text in result.stdout, (ext,result)
        proof[ext] = result.stdout.strip().removeprefix(str(work)+'/')
    with zipfile.ZipFile(work/'nested.zip','w') as archive:
        archive.write(work/'sample.xlsx','folder/TABLE.XLSX')
    row = subprocess.check_output([cli,'NEEDLE',work/'nested.zip'],text=True)
    assert '!/folder/TABLE.XLSX:Budget · 第 7 行:left\tNEEDLE\tright' in row
    assert subprocess.run([cli,'Budget',work/'sample.xlsx'],capture_output=True).returncode == 1
    for filename in ('scan.pdf','sample.docx'):
        r = subprocess.run([cli,'IMAGEONLY',work/filename],capture_output=True)
        assert r.returncode == 1 and not r.stdout, r
    with zipfile.ZipFile(work/'sample.docx') as word:
        assert any(n.startswith('word/media/') for n in word.namelist())
    proof['imageOnly'] = '扫描 PDF 和 Word 内嵌图片均为零命中'
    missing = subprocess.run([cli,'NEEDLE',work/'sample.pdf'], capture_output=True, text=True,
                             env=dict(os.environ,LITEGREP_PDFTOTEXT=str(work/'missing-tool')))
    assert missing.returncode == 2 and 'Poppler' in missing.stderr, missing
    bad = work/'broken.pdf'
    bad.write_text('not a PDF')
    assert subprocess.run([cli,'NEEDLE',bad,work/'sample.pdf'],capture_output=True).returncode == 2
    if desktop:
        with Desktop() as d:
            for ext in ('docx','xlsx','pptx','pdf'):
                run_search(d,work/('sample.'+ext),'NEEDLE' if ext == 'docx' else None)
                d.wait("document.querySelector('button.document-line mark')?.textContent==='NEEDLE'")
                d.js("document.querySelector('button.document-line').dispatchEvent(new MouseEvent('dblclick',{bubbles:true}))")
                d.wait("document.querySelector('#source-lines .is-marked mark')?.textContent==='NEEDLE'")
                title = d.js("return byId('source-location').textContent")
                assert expected[ext][0] in title, title
                assert d.js("return document.querySelector('#source-lines .is-marked .line-text').textContent")==expected[ext][1]
                proof[ext+' preview'] = title.split('sample.')[-1]
                d.js("byId('return-to-results').click()")
    return proof


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--desktop',action='store_true')
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as tmp:
        print(json.dumps(verify(Path(tmp),args.desktop),ensure_ascii=False,indent=2))
