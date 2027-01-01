import os, subprocess as sp, time, json, tempfile
from pathlib import Path
import jsonschema
os.chdir(Path(__file__).resolve().parent)
app='build/host/fm190d'
schema=json.loads(Path('fm190-runtime.schema.json').read_text())
jsonschema.Draft202012Validator.check_schema(schema)
validator=jsonschema.Draft202012Validator(schema)
def load(s):
    j=json.loads(s); validator.validate(j);return j
trace=Path('faults.txt').read_text()
a=list(map(load,sp.check_output([app,'--replay'],input=trace,text=True).splitlines()))
assert len(a)==11 and all(x['source']=='replay' for x in a)
x,y,z=a[:3]
assert (x['sim'],x['registration'],x['packet_attached'],x['rat'],x['cell'],x['band'],x['heartbeat'])==('present','registered','yes','NSA',456,'n78','healthy')
assert x['ipv4']['routing']==x['ipv4']['ip_passthrough']=='met' and x['ipv6']['routing']==x['bridge']=='blocked'
assert y['rat']=='SA' and y['bridge']=='met' and y['ipv4']['bearer']=='disconnected' and y['ipv6']['bearer']=='connected'
assert z['ipv4']['bearer']==z['band']==z['apn']=='unknown' and z['cell'] is None
assert [j['thermal'] for j in a[3:7]]==['hot']*3+['normal']
assert a[7]['heartbeat']=='unknown' and all(j['heartbeat']=='fault' and j['thermal']=='critical' for j in a[8:])
assert a[10]['sim']=='unknown'
print('replay + schema:',len(a),'frames OK')
with tempfile.TemporaryDirectory(dir='build') as tmp:
    inp=Path(tmp)/'source'; out=Path(tmp)/'runtime.json'
    cmd=[app,'--input',inp,'--output',out]
    def once():
        data=sp.check_output(cmd+['--once']);assert data==out.read_bytes();return load(data)
    j=once();assert j['source']=='none' and j['sim']==j['thermal']==j['heartbeat']==j['ipv6']['bearer']=='unknown'
    assert out.stat().st_mode&0o777==0o600
    inp.write_text(trace.splitlines()[0][4:]);assert once()['source']=='none'
    inp.write_text(f'at={int(time.time())} '+trace.splitlines()[0].split(' ',2)[2]);inp.chmod(0o666);assert once()['source']=='none'
    inp.chmod(0o600);out.unlink()
    proc=sp.Popen(cmd)
    try:
        end=time.monotonic()+6
        while not out.exists() and time.monotonic()<end:time.sleep(.02)
        first=load(out.read_bytes());ino=out.stat().st_ino
        assert first['sequence']==1 and first['source']==('snapshot' if os.getuid()==0 else 'none')
        inp.unlink()
        while time.monotonic()<end:
            j=load(out.read_bytes())
            if j['sequence']>1:break
            time.sleep(.02)
        assert j['sequence']==2 and j['source']=='none' and j['sim']=='unknown' and out.stat().st_ino!=ino
    finally:proc.terminate();proc.wait(timeout=3)
print('once + stale + permissions + periodic atomic update + source loss OK')
