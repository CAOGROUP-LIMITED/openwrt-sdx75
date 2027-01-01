from pathlib import Path
import subprocess as sp, tempfile, os, hashlib, fcntl
exe=Path('target/debug/fm190-app').resolve()
def run(*args,code=0,cut='',root=None):
    p=sp.run([exe,'--sandbox',root or s,*args],env=dict(os.environ,FM_CUT=cut),capture_output=True,text=True,timeout=5)
    assert p.returncode==code,(args,p)
    return p.stdout if not code else p.stderr

def snapshot():return {x.name:(x.stat().st_ino,x.stat().st_mtime_ns,x.stat().st_size) for x in s.iterdir()}
def install(v,**kw):return run('install','probe',str(v),'in-'+str(v),**kw)
def active(v):
    assert f'active probe {v} app-{h[v]}\n' in run('status')
    path=s/('app-'+h[v]);assert path.read_bytes()==(s/f'in-{v}').read_bytes()
    assert sp.check_output([path])==f'{v}\n'.encode()
with tempfile.TemporaryDirectory(dir=Path.cwd()) as tmp:
    t=Path(tmp);s=t/'fm190-sandbox';s.mkdir(mode=0o700)
    assert sp.run([exe,'status'],capture_output=True).returncode==1
    h={}
    for v in range(1,4):
        b=f'#!/bin/sh\nprintf "{v}\\n"\n'.encode();(s/f'in-{v}').write_bytes(b);h[v]=hashlib.sha256(b).hexdigest()
    install(1,code=1)
    (s/'trusted').write_text(''.join(f'probe {v} {h[v]}\n' for v in h))
    before=snapshot();run('install','probe','2','in-1',code=1);run('install','../probe','1','in-1',code=1);run('install','probe','1','in-../x',code=1)
    assert before==snapshot()
    (t/'alias').symlink_to(t);run('status',root=t/'alias'/s.name,code=1)
    (s/'in-link').symlink_to(s/'in-1');run('install','probe','1','in-link',code=1);(s/'in-link').unlink()
    os.link(s/'in-1',s/'in-link');install(1,code=1);(s/'in-link').unlink()
    os.mkfifo(s/'in-fifo');run('install','probe','1','in-fifo',code=1);(s/'in-fifo').unlink()
    fd=os.open(s,os.O_RDONLY);fcntl.flock(fd,fcntl.LOCK_EX);install(1,code=1);os.close(fd)
    print('PASS sandbox, lock, traversal, symlink, hardlink, FIFO, missing/wrong trust')
    install(1);active(1);before=snapshot();assert 'unchanged' in install(1);assert snapshot()==before
    install(2);active(2);run('rollback','probe');active(1);run('rollback','probe');active(2)
    for stage in ['charged','payload-ready','published','index-ready','committed','gc']:
        if stage=='gc':install(1);install(2)
        install(3,cut=stage,code=77);run('recover');before=snapshot();run('recover');assert snapshot()==before
        active(3 if stage in ['committed','gc'] else 2);assert len(list(s.glob('app-*')))==2 and not (s/'.pending').exists()
        print('PASS crash/recover',stage)
    run('rollback','probe',cut='index-ready',code=77);run('recover');active(3)
    run('uninstall','probe',cut='committed',code=77);run('recover');assert not list(s.glob('app-*'))
    install(1);run('uninstall','probe');assert 'active' not in run('status')
    print('PASS runnable payload, no-op, rollback, uninstall and interrupted mutations')
    (s/'in-large').write_bytes(bytes(4<<20));before=snapshot();assert 'hit' in run('cache','in-large','in-large');assert 'Space' in run('cache','in-large','in-1',code=1);assert before==snapshot()
    with (s/'in-large').open('wb') as f:f.truncate(56<<20)
    assert 'Space' in install(1,code=1);(s/'in-large').unlink()
    install(1);p=s/'index';old=p.read_bytes();p.write_bytes(old+b'x');run('recover',code=1);p.write_bytes(old)
    blob=s/('app-'+h[1]);blob.chmod(0o600);blob.write_bytes(b'x');run('recover',code=1);run('uninstall','probe')
    for i in range(130):
        try:install(1);run('uninstall','probe')
        except AssertionError as e:
            assert 'hourly quota' in str(e);break
    else:raise AssertionError('missing quota')
    print('PASS cache exact cap/hit/overflow, no fallback, peak refusal, damaged index/payload, persistent quota')
