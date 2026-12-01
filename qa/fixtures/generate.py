"""Generate isolated search inputs. Large profiles are created only on request."""
import argparse
import gzip
import io
from pathlib import Path
import shutil
import tarfile
import zipfile

HERE = Path(__file__).resolve().parent
DEMO = HERE.parents[1] / 'src-tauri/resources/demo'


def build_profile(profile, output):
    output = Path(output)
    output.mkdir(parents=True, exist_ok=True)
    if profile == 'demo':
        shutil.copytree(DEMO, output, dirs_exist_ok=True)
    elif profile.startswith('million'):
        files = 100 if profile == 'million-many' else 1
        rows = 1_000_000 // files + int(profile == 'million-plus')
        for number in range(files):
            with (output / f'{number:03}.log').open('wb') as stream:
                for line in range(1, rows + 1):
                    detail=(' 中文说明 '+('字段 '*56)+'WARN' if profile=='million-many' and line%64==0 else '')
                    stream.write(f'{line:07} HIT{detail}\n'.encode())
    elif profile == 'mixed':
        record = '就绪\r\n命中 ERROR HIT\r\n末行'.encode()
        (output / 'ok.txt').write_bytes(record)
        members = {'inner.log.gz': gzip.compress(record, mtime=0), 'empty': b'',
                   'picture.txt': b'\x89PNG\r\n\x1a\nHIT', 'binary': b'HIT\0\xff'}
        with zipfile.ZipFile(output / 'outer.zip', 'w') as archive:
            for name, data in members.items():
                archive.writestr(zipfile.ZipInfo(name), data)
        (output / 'multi.gz').write_bytes(gzip.compress(b'first\n', mtime=0)
                                          + gzip.compress(record, mtime=0))
        (output / 'single.gz').write_bytes(members['inner.log.gz'])
        buf = io.BytesIO()
        with tarfile.open(fileobj=buf, mode='w') as archive:
            info = tarfile.TarInfo('folder/test.log')
            info.size = len(record)
            archive.addfile(info, io.BytesIO(record))
        (output / 'logs.tar.gz').write_bytes(gzip.compress(buf.getvalue(), mtime=0))
        for encoding, bom in [('utf-8', b''), ('gbk', b''), ('utf-16le', b'\xff\xfe'),
                              ('utf-16be', b'\xfe\xff')]:
            (output / encoding).write_bytes(bom + record.decode().encode(encoding))
        for fixture in (HERE / 'rar').glob('*.rar'):
            shutil.copyfile(fixture, output / fixture.name)
    else:
        raise ValueError(f'Unknown profile {profile}')
    return output


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('profile', choices=['demo','mixed','million','million-plus','million-many'])
    parser.add_argument('output', type=Path)
    args = parser.parse_args()
    build_profile(args.profile, args.output)
