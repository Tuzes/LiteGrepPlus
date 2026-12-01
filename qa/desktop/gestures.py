import os
from pathlib import Path
import subprocess
import time
from .native import ROOT


def xdo(d,*args):
    return subprocess.check_output(['xdotool',*map(str,args)],env=d.env,timeout=8,text=True).strip()


def native_drop(d,paths,out):
    process=subprocess.Popen(['/usr/bin/python3',ROOT/'qa/desktop/drag_source.py',*paths],env=d.env)
    try:
        xdo(d,'search','--sync','--name','LiteGrep QA drag source')
        xdo(d,'mousemove',1100,60,'mousedown',1)
        for x,y in [(1070,68),(1000,90),(900,110),(650,130),(300,160),(130,170)]:
            xdo(d,'mousemove',x,y);time.sleep(.08)
        d.wait("document.querySelector('.sidebar').classList.contains('native-drop')",3)
        d.screenshot(out/'drop-overlay.png')
        xdo(d,'mouseup',1)
        d.wait("!document.querySelector('.sidebar').classList.contains('native-drop')")
        actual=d.js('return picked')
        assert actual==list(map(str,paths)),actual
        return {'paths':actual,'display':d.js('return scopeInput.value'),'source':'GTK text/uri-list'}
    finally:
        xdo(d,'mouseup',1);process.terminate();process.wait(timeout=5)


def enter_dialog_path(d,path):
    # GTK uses Ctrl+L in both the open and save chooser. No file-manager paths are guessed.
    chooser=xdo(d,'search','--onlyvisible','--sync','--name','^(Open|Save|Select).*').splitlines()[-1]
    xdo(d,'windowfocus',chooser);xdo(d,'key','ctrl+l');time.sleep(.15)
    # Paste once so filename completion cannot modify a partially typed path.
    subprocess.run(['xclip','-selection','clipboard'],input=str(path).encode(),env=d.env,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL,check=True)
    xdo(d,'key','ctrl+a');xdo(d,'key','ctrl+v');time.sleep(.15);xdo(d,'key','Return')
    for _ in range(30):
        active=subprocess.run(['xdotool','search','--onlyvisible','--name','^(Open|Save|Select).*'],env=d.env,stdout=subprocess.DEVNULL)
        if active.returncode:break
        time.sleep(.1)
