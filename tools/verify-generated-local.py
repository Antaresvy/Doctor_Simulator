#!/usr/bin/env python3
"""Check deterministic generated artifacts without overwriting the user's tree."""
import argparse
import base64
import gzip
import hashlib
import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
def sha(data):
    return hashlib.sha256(data).hexdigest()

def run(argv, cwd, env=None):
    print("+", " ".join(map(str,argv)), flush=True)
    subprocess.run(argv,cwd=cwd,env=env,check=True)

def verify_labs():
    with tempfile.TemporaryDirectory(prefix="clinic-local-labs-") as folder:
        root=Path(folder)
        shutil.copytree(ROOT/'database',root/'database')
        (root/'tools').mkdir()
        script=shutil.copy2(ROOT/'tools/build_simulated_labs.py',root/'tools')
        run([sys.executable,script],root)
        expected=(ROOT/'database/simulated-labs.json').read_bytes()
        actual=(root/'database/simulated-labs.json').read_bytes()
        if actual!=expected:
            raise SystemExit(f"Generated laboratory data differs: tracked {sha(expected)}, regenerated {sha(actual)}")
        print(f"Laboratory generation matches (SHA-256 {sha(actual)}).")

def payload(js):
    match=re.search(rb'const data\s*=\s*"([A-Za-z0-9+/=]+)"',js)
    if not match:raise SystemExit("engine.js does not contain the expected compressed WASM payload")
    return gzip.decompress(base64.b64decode(match[1],validate=True))

def verify_engine():
    # Two fully independent target directories, never overwrite engine.js.
    # Independent targets can be large; keep them on the repository's disk
    # rather than exhausting a machine's /tmp tmpfs. This ignored directory
    # is only the parent; all new build artifacts are private temporary dirs.
    ignored=ROOT/'engine/target'
    ignored.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="clinic-local-build-",dir=ignored) as folder:
        root=Path(folder)
        shutil.copytree(ROOT/'engine',root/'engine',ignore=shutil.ignore_patterns('target'))
        shutil.copytree(ROOT/'database',root/'database')
        env={**os.environ,'CARGO_NET_OFFLINE':'true'}
        compiled=[]
        for index in (1,2):
            target=root/f'target-{index}'
            build_env={**env,'CARGO_TARGET_DIR':str(target)}
            run([sys.executable,str(root/'engine/build.py')],root,build_env)
            js=(root/'engine.js').read_bytes()
            wasm=(target/'wasm32-unknown-unknown/release/clinic_web.wasm').read_bytes()
            if payload(js)!=wasm:raise SystemExit("Embedded Wasm differs from its raw build")
            compiled.append((js,wasm))
            print(f"build {index}: JS {sha(js)}, raw WASM {sha(wasm)}")
        if compiled[0]!=compiled[1]:raise SystemExit("Local independent builds differ")
        tracked=(ROOT/'engine.js').read_bytes()
        if payload(tracked)!=compiled[0][1]:
            raise SystemExit("Shipped raw Wasm differs from this local toolchain's reproducible build; "
                             "verify the recorded toolchain or regenerate in an authorized isolated checkout. "
                             f"shipped={sha(payload(tracked))}")
        if tracked!=compiled[0][0]:
            raise SystemExit(f"Local wrapper/compression differs despite matching Wasm (shipped={sha(tracked)})")
        run(['cargo','build','--lib','--locked','--offline','--target','wasm32-unknown-unknown','--manifest-path',
             str(root/'engine/Cargo.toml'),'--target-dir',str(root/'target-debug')],root,env)
        print("Two independent release builds agree with the shipped bundle; debug build succeeded.")

if __name__=='__main__':
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('artifact',choices=['labs','wasm'])
    (verify_labs if parser.parse_args().artifact=='labs' else verify_engine)()
