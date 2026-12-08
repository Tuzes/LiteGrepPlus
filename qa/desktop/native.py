"""Drive an installed GTK WebKit application over W3C WebDriver."""
import base64
import json
import os
from pathlib import Path
import socket
import subprocess
import tempfile
import time
from urllib.request import Request,urlopen
from urllib.error import HTTPError,URLError

ROOT=Path(__file__).resolve().parents[2]


class Desktop:
    def __init__(self,profile=None,keep_guide=False,fixture_search=False):
        self.keep_guide=keep_guide
        self.profile=profile
        self.fixture_search=fixture_search

    def __enter__(self):
        self.temp=tempfile.TemporaryDirectory(prefix='litegrep-desktop-')
        self.work=Path(self.temp.name)
        self.driver=None
        self.session=''
        binary=os.environ.get('LITEGREP_DESKTOP',str(ROOT/'target/release/litegrep-desktop'))
        with socket.socket() as sock:
            sock.bind(('127.0.0.1',0));port=sock.getsockname()[1]
        self.base=f'http://127.0.0.1:{port}'
        profile=self.profile or self.work
        env=dict(os.environ,TAURI_WEBVIEW_AUTOMATION='true',XDG_CONFIG_HOME=str(profile/'config'),XDG_CACHE_HOME=str(profile/'cache'),XDG_DATA_HOME=str(profile/'data'))
        scratch=self.work/'tmp';scratch.mkdir()
        env['TMPDIR']=str(scratch)
        command=[os.environ.get('WEBKIT_DRIVER','WebKitWebDriver'),'-p',str(port)]
        self.screen=None
        if not env.get('DISPLAY'):
            self.screen=subprocess.Popen(['Xvfb','-displayfd','1','-screen','0','1280x800x24','-nolisten','tcp'],stdout=subprocess.PIPE,stderr=subprocess.DEVNULL,text=True)
            env['DISPLAY']=':'+self.screen.stdout.readline().strip()
        self.env=env
        self.log=(self.work/'driver.log').open('w')
        self.driver=subprocess.Popen(command,env=env,stdout=self.log,stderr=subprocess.STDOUT,start_new_session=True)
        try:
            for _ in range(100):
                try:
                    self.request('/status');break
                except URLError:
                    if self.driver.poll() is not None:raise RuntimeError((self.work/'driver.log').read_text())
                    time.sleep(.1)
            session=self.request('/session',{'capabilities':{'alwaysMatch':{'webkitgtk:browserOptions':{'binary':binary}}}})
            self.session='/session/'+session['sessionId']
            self.request(self.session+'/execute/async',{
                'script':'workbenchReady.then(arguments[arguments.length-1])','args':[]})
            if not self.keep_guide:
                self.js("if(document.querySelector('#guide-dialog')?.open) document.querySelector('#guide-skip').click()")
            if self.fixture_search:
                self.load_fixture_search()
            return self
        except BaseException:
            self.__exit__(None,None,None)
            raise

    def request(self,path,data=None,method=None):
        req=Request(self.base+path,method=method or ('POST' if data is not None else 'GET'),
                    data=json.dumps(data).encode() if data is not None else None,headers={'Content-Type':'application/json'})
        try:
            with urlopen(req,timeout=120) as resp:return json.load(resp)['value']
        except HTTPError as err:
            raise RuntimeError(err.read().decode()) from err

    def js(self,code,*args):
        return self.request(self.session+'/execute/sync',{'script':code,'args':args})

    def load_fixture_search(self):
        config=json.loads((ROOT/'qa/fixtures/config/prototype-v1.json').read_text(encoding='utf8'))
        paths=sorted((ROOT/'src-tauri/resources/demo').glob('*/*'))
        self.js("applyConfig(arguments[0]);setPaths(arguments[1]);runButton.click()",config,list(map(str,paths)))
        self.wait("!running && results?.groups.reduce((sum, group) => sum + group.hits, 0)===12")

    def wait(self,expr,timeout=30):
        start=time.monotonic()
        while time.monotonic()-start<timeout:
            value=self.js('return '+expr)
            if value:return value
            time.sleep(.04)
        raise TimeoutError(f'{expr}: '+str(self.js("return document.querySelector('#status')?.textContent")))

    def screenshot(self,path):
        path.parent.mkdir(parents=True,exist_ok=True)
        path.write_bytes(base64.b64decode(self.request(self.session+'/screenshot')))

    def __exit__(self,*unused):
        import signal
        try:
            if self.session:self.request(self.session,method='DELETE')
        finally:
            if self.driver and self.driver.poll() is None:
                os.killpg(self.driver.pid,signal.SIGTERM)
                self.driver.wait(timeout=10)
            if self.screen:
                self.screen.terminate();self.screen.wait(timeout=10)
            self.log.close();self.temp.cleanup()
