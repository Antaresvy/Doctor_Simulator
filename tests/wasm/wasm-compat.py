"""Validate the shipped Wasm without reference-types, with known-good/bad controls.

Requires WebAssembly Binary Toolkit's wasm-validate on PATH (CI pins its
version). This gate is intentionally not a claim of full MVP compatibility:
it checks clients which otherwise support the validator's default features.
"""
import base64
import gzip
import re
import subprocess
import sys
import tempfile
from pathlib import Path


def packed_wasm() -> bytes:
    source = (Path(__file__).resolve().parents[2] / 'web/generated/engine.js').read_text(encoding='ascii')
    data = re.search(r'const data = "([A-Za-z0-9+/=]+)";', source)
    if data is None:
        raise ValueError('Could not find embedded WebAssembly in web/generated/engine.js')
    return gzip.decompress(base64.b64decode(data.group(1), validate=True))


def control(table_index: bytes) -> bytes:
    # (module (type (func)) (table 1 funcref)
    #   (func i32.const 0 call_indirect (type 0)))
    prefix = bytes.fromhex('00 61 73 6d 01 00 00 00 01 04 01 60 00 00 '
                           '03 02 01 00 04 04 01 70 00 01')
    body = bytes.fromhex('00 41 00 11 00') + table_index + bytes([0x0b])
    return prefix + bytes([10, len(body) + 2, 1, len(body)]) + body


def validate(path: Path, enabled: bool = False) -> subprocess.CompletedProcess:
    args = ['wasm-validate']
    if not enabled:
        args.append('--disable-reference-types')
    return subprocess.run([*args, str(path)], capture_output=True, text=True)


def main() -> None:
    with tempfile.TemporaryDirectory(prefix='clinic-wasm-compat-') as temp:
        root = Path(temp)
        canonical = root / 'canonical.wasm'
        padded = root / 'padded.wasm'
        shipped = root / 'engine.wasm'
        canonical.write_bytes(control(b'\x00'))
        padded.write_bytes(control(bytes.fromhex('80 80 80 80 00')))
        shipped.write_bytes(packed_wasm())

        # Both controls are legal with reference-types; only the canonical
        # reserved zero is accepted by the older reference-types-off rule.
        for path, enabled in [(canonical, False), (canonical, True), (padded, True)]:
            result = validate(path, enabled)
            if result.returncode:
                sys.exit(f'Valid control unexpectedly rejected: {result.stderr}')
        rejected = validate(padded)
        if rejected.returncode == 0 or 'call_indirect reserved value must be 0' not in rejected.stderr:
            sys.exit(f'Padded legacy table index was not rejected as expected: {rejected.stderr}')
        print('Reference-types-off validation controls: PASS')

        result = validate(shipped)
        if result.returncode:
            sys.exit(f'Shipped WebAssembly is incompatible with reference-types-off validation:\n{result.stderr}')
        print('Shipped WebAssembly reference-types-off validation: PASS')


if __name__ == '__main__':
    main()
