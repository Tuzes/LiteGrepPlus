"""Build the native installer and independent CLI on the target operating system."""
import argparse
import hashlib
import json
from pathlib import Path
import platform
import shutil
import subprocess
import tempfile

ROOT=Path(__file__).resolve().parents[1]


def target_name():
    return {'Linux':'linux','Windows':'windows','Darwin':'macos'}[platform.system()]+'-'+{'x86_64':'x64','amd64':'x64','arm64':'arm64','aarch64':'arm64'}[platform.machine().lower()]


def digest(path):
    with path.open('rb') as file:return hashlib.file_digest(file,'sha256').hexdigest()


def build_platform(run):
    name=target_name()
    version=json.loads((ROOT/'src-tauri/tauri.conf.json').read_text(encoding='utf8'))['version']
    if name not in ['linux-x64','windows-x64','macos-arm64']:
        raise ValueError(f'Unsupported release target {name}')
    out=ROOT/'dist'/name;out.mkdir(parents=True,exist_ok=True)
    evidence=ROOT/'artifacts/qa'/run/name/'T16';evidence.mkdir(parents=True,exist_ok=True)
    cli='litegrep.exe' if name.startswith('windows') else 'litegrep'
    def command(args):
        subprocess.run(list(map(str,args)),cwd=ROOT,check=True)
    command(['cargo','build','--workspace','--release','--locked','--features','litegrep-desktop/custom-protocol'])
    shutil.copy2(ROOT/'target/release'/cli,out/cli)
    if name=='linux-x64':
        # The text-only application uses system WebKitGTK and has no media resources.
        with tempfile.TemporaryDirectory() as tmp:
            stage=Path(tmp)
            files={'usr/bin/litegrep':out/cli,'usr/bin/litegrep-desktop':ROOT/'target/release/litegrep-desktop',
                   'usr/share/icons/hicolor/256x256/apps/litegrepplus.png':ROOT/'src-tauri/icons/icon.png'}
            for dest,src in files.items():
                (stage/dest).parent.mkdir(parents=True,exist_ok=True);shutil.copy2(src,stage/dest)
            licenses=stage/'usr/share/doc/litegrepplus';licenses.mkdir(parents=True)
            shutil.copy2(ROOT/'native/vendor/COPYING',licenses/'libarchive-COPYING')
            shutil.copy2(ROOT/'native/vendor/zip-4.6.1/LICENSE',licenses/'zip-LICENSE')
            (stage/'DEBIAN').mkdir()
            (stage/'DEBIAN/control').write_text(f'Package: litegrepplus\nVersion: {version}\nArchitecture: amd64\nMaintainer: LiteGrepPlus\nDepends: libwebkit2gtk-4.1-0, libgtk-3-0, libxdo3\nRecommends: poppler-utils, libreoffice-writer, libreoffice-calc, libreoffice-impress\nDescription: Desktop and command-line text search with archive support\n')
            desktop=stage/'usr/share/applications/litegrepplus.desktop';desktop.parent.mkdir(parents=True)
            desktop.write_text('[Desktop Entry]\nType=Application\nName=LiteGrep+\nExec=litegrep-desktop\nIcon=litegrepplus\nCategories=Utility;\nTerminal=false\n')
            deb=out/'LiteGrepPlus.deb'
            command(['dpkg-deb','--build','--root-owner-group',stage,deb])
        installer=deb
    else:
        kind='msi' if name=='windows-x64' else 'dmg'
        command(['node',ROOT/'qa/node_modules/@tauri-apps/cli/tauri.js','build','--bundles',kind,'--ci','--','--locked'])
        built=list((ROOT/'target/release/bundle'/kind).glob(f'*_{version}_*.{kind}'))
        if len(built)!=1:raise ValueError(f'Ambiguous bundle path {built}')
        installer=out/('LiteGrepPlus.'+kind);shutil.copy2(built[0],installer)
    manifest={'platform':name,'rustc':subprocess.check_output(['rustc','-V'],text=True).strip(),
              'files':{p.relative_to(ROOT).as_posix():digest(p) for p in [out/cli,installer]},
              'archiveSource':digest(ROOT/'native/vendor/libarchive-3.8.2.tar.gz')}
    (evidence/'package-manifest.json').write_text(json.dumps(manifest,indent=2)+'\n')
    return manifest


if __name__=='__main__':
    parser=argparse.ArgumentParser(description=__doc__);parser.add_argument('--run',default='rc1')
    print(build_platform(parser.parse_args().run))
