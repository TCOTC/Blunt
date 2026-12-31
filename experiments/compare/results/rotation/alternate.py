"""Alternate complete rounds in isolated copies of the same frozen driver."""
from __future__ import annotations

import argparse
import json
import shutil
import subprocess
import sys
from datetime import datetime, timezone
from pathlib import Path

sys.path.insert(0, str(Path('experiments/compare').resolve()))
import adapter
import bench
import compare_builds
import paired_docs
import report

SIDES = ('before', 'after')
ENGINES = ['blunt', 'pulldown', 'md4c']
ROUNDS = 6
CORE = 10

def read(path):
    return json.loads(path.read_bytes())

def require(test, message):
    if not test:
        raise ValueError(message)

def current(folder):
    return folder / 'experiments/compare'

def snapshot(folder):
    file = folder / 'samples.jsonl'
    data = file.read_bytes() if file.exists() else b''
    return dict(rows=data.count(b'\n'), sha256=adapter.digest(data))

def prepare(root, before, after, previous):
    docs, sha = paired_docs.coverage(adapter.HERE / 'results/coverage')
    meta, checks = paired_docs.plan(docs, sha, 'all')
    root.mkdir()
    for side, (source, exe) in zip(SIDES, [(before, previous), (after, adapter.RUST)], strict=True):
        dest = root / side
        receipt = read(source / 'source.json')
        require(receipt['artifacts'][adapter.RUST.name] == adapter.digest(exe.read_bytes()), 'program differs from receipt')
        require((source / 'checks.csv').read_bytes() == checks, 'frozen document checks changed')
        original = read(source / 'replay.json')
        require(all(original[k] == v for k, v in meta.items()), 'replay evidence differs')
        for k in meta['ids']:
            row = docs[k]['blunt']
            for ext, key in [('md', 'input_sha256'), ('html', 'h1')]:
                path = source / 'inputs' / f'doc_{k}.{ext}'
                require(adapter.digest(path.read_bytes()) == row[key], f'changed {path}')
                (dest/'inputs').mkdir(parents=True,exist_ok=True)
                shutil.copyfile(path, dest/'inputs'/path.name)
        for name in ['source.json', 'checks.csv']:
            shutil.copyfile(source/name, dest/name)
        files = [(exe, adapter.RUST), (adapter.command('md4c')[0], adapter.command('md4c')[0])]
        for name in compare_builds.DRIVER:
            files.append((adapter.HERE/name, adapter.HERE/name))
        for actual, relative in files:
            path = dest/relative.relative_to(adapter.ROOT)
            path.parent.mkdir(exist_ok=True,parents=True)
            shutil.copyfile(actual,path)
    require(read(root/'before/source.json')['artifacts'][adapter.RUST.name] !=
            read(root/'after/source.json')['artifacts'][adapter.RUST.name], 'identical builds')
    (root/'driver.json').write_text(json.dumps(dict(sha=sha, compare=adapter.digest(Path(__file__).read_bytes()),
        core=CORE, rounds=ROUNDS, engines=ENGINES, documents=meta['ids'], checks=meta['checks']),indent=2)+'\n')

def schedule(root):
    spec = read(root/'driver.json')
    require((spec['rounds'], spec['engines'], spec['core']) == (ROUNDS, ENGINES, CORE), 'changed plan')
    per_round = len(spec['documents']) * len(ENGINES)
    for index in range(ROUNDS):
        for side in SIDES[::(1 if index%2==0 else -1)]:
            yield index,side,per_round

def verify_prefix(folder):
    path = folder / 'build.json'
    if not path.exists():
        require(not (folder / 'samples.jsonl').exists(), 'orphan samples')
        return 0
    config = read(path)
    require(config['core'] == CORE and config['engines'] == ENGINES and config['rounds']==ROUNDS, 'wrong build plan')
    receipt = read(folder/'source.json')
    require(config['files'][adapter.RUST.name] == receipt['artifacts'][adapter.RUST.name], 'wrong executable')
    plan = bench.schedule(folder,config)
    keys = list(plan)
    accepted = 0
    for key, row in bench.checked_records(folder,config,plan):
        require(key==keys[accepted], 'different global sample order')
        accepted += row['valid']
    return accepted

def save(root, start, end, side, index, before, after):
    item = dict(start=start, end=end, side=side, round=index, before=before, after=after)
    with (root/'turns.jsonl').open('a', encoding='utf-8',newline='\n') as f:
        f.write(json.dumps(item,separators=(',',':'))+'\n')

def now():
    return datetime.now(timezone.utc).isoformat(timespec='microseconds')

def run(root):
    spec=read(root/'driver.json')
    require(spec['compare']==adapter.digest(Path(__file__).read_bytes()), 'driver changed')
    docs, sha = paired_docs.coverage(adapter.HERE / 'results/coverage')
    meta, checks = paired_docs.plan(docs, sha, 'all')
    require(sha==spec['sha'] and meta['ids']==spec['documents'] and spec['checks']==meta['checks'],'changed cohort')
    turns=list(bench.records(root/'turns.jsonl'))
    for name in SIDES:
        folder=root/name
        require((folder/'checks.csv').read_bytes()==checks,'checklist changed')
        require(snapshot(folder)==(turns[-1]['after'][name] if turns else dict(rows=0,sha256=adapter.digest(b''))), 'unrecorded samples')
        for file in compare_builds.DRIVER:
            require((current(folder)/file).read_bytes()==(adapter.HERE/file).read_bytes(),'driver copy changed')
        exe=folder / adapter.RUST.relative_to(adapter.ROOT)
        require(adapter.digest(exe.read_bytes())==read(folder/'source.json')['artifacts'][adapter.RUST.name], 'program differs')
        control=adapter.command('md4c')[0]
        require((folder/control.relative_to(adapter.ROOT)).read_bytes()==control.read_bytes(),'control changed')
    for index,side,count in schedule(root):
        folder=root/side
        done=verify_prefix(folder)
        stop=(index+1)*count
        if done>=stop:
            continue
        require(done>=index*count, 'previous round incomplete')
        require(verify_prefix(root/(SIDES[1] if side==SIDES[0] else SIDES[0]))==(index+(side==SIDES[1-index%2]))*count,
                'other side out of order')
        while done<stop:
            before={name:snapshot(root/name) for name in SIDES}
            start=now()
            print('starting',index,side,done,flush=True)
            task=subprocess.run([sys.executable, '-B', current(folder)/'bench.py', '--folder',folder,'--rounds',str(ROUNDS),
                            '--core',str(CORE),'--engines',*ENGINES,'--limit',str(stop-done),'--wait','30'])
            after={name:snapshot(root/name) for name in SIDES}
            save(root,start,now(),side,index,before,after)
            task.check_returncode()
            new=verify_prefix(folder)
            require(done<=new<=stop,'overrun')
            if done==new:
                print('deferred on',side,index,flush=True)
                return
            done=new
    print('complete',flush=True)

if __name__=='__main__':
    cli=argparse.ArgumentParser()
    cli.add_argument('root',type=Path)
    cli.add_argument('--prepare',nargs=3,type=Path)
    args=cli.parse_args()
    if args.prepare:
        prepare(args.root,*args.prepare)
    else:
        run(args.root)
