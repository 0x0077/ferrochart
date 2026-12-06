#!/usr/bin/env python3
"""Repository rules that rustc and clippy do not check. Run by scripts/check.sh.

- Each crate depends only on its allowed crates (normal and build dependencies).
- Every type in core's frame.rs is Copy, except the owning containers.
- Frame types carry spans as Span/IdxSpan, never std::ops::Range.

Usage: scripts/lint.py
"""
import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

RENDER = {'ferrochart-core', 'ferrochart-text', 'wgpu', 'bytemuck', 'raw-window-handle'}
WINIT = RENDER | {'ferrochart-render-wgpu', 'ferrochart-render-cpu', 'ferrochart-indicators',
                  'tiny-skia', 'winit', 'pollster'}
BINDING = WINIT | {'ferrochart-winit', 'ferrochart-orderflow', 'ferrochart-plot'}
ALLOWED = {
    'ferrochart-core': {'smallvec', 'serde', 'rayon'},
    'ferrochart-indicators': {'ferrochart-core'},
    'ferrochart-plot': {'ferrochart-core'},
    'ferrochart-text': {'ab_glyph', 'cosmic-text', 'unicode-segmentation'},
    'ferrochart-render-cpu': {'ferrochart-core', 'ferrochart-text', 'tiny-skia'},
    'ferrochart-render-wgpu': RENDER,
    'ferrochart-orderflow': {'ferrochart-core', 'ferrochart-render-wgpu', 'wgpu', 'bytemuck'},
    'ferrochart-winit': WINIT,
    'ferrochart-wasm': BINDING | {'wasm-bindgen', 'js-sys', 'web-sys', 'wasm-bindgen-futures',
                                  'console_error_panic_hook'},
    'ferrochart-py': BINDING | {'pyo3', 'numpy'},
    'ferrochart-ffi': BINDING | {'cbindgen'},
}
# Frame types that own buffers and therefore cannot be Copy.
NOT_COPY = {'Frame', 'FramePools', 'Layer'}

errors = []


def check_deps():
    out = subprocess.run(['cargo', 'metadata', '--format-version', '1', '--no-deps'],
                         cwd=ROOT, check=True, capture_output=True, text=True).stdout
    for pkg in json.loads(out)['packages']:
        allowed = ALLOWED.get(pkg['name'])
        if allowed is None:
            continue
        deps = {d['name'] for d in pkg['dependencies'] if d['kind'] in (None, 'build')}
        for dep in sorted(deps - allowed):
            errors.append(f'{pkg["name"]} depends on `{dep}`, which is not on its allowed list '
                          f'(scripts/lint.py ALLOWED); add it to the design first')


def check_frame():
    path = ROOT / 'crates/ferrochart-core/src/frame.rs'
    lines = path.read_text().splitlines()
    derives = []
    for no, line in enumerate(lines, 1):
        s = line.strip()
        if s.startswith('#[') and 'derive(' in s:
            derives.append(s)
            continue
        m = re.match(r'pub (?:struct|enum) (\w+)', s)
        if m:
            name = m.group(1)
            copy = any(re.search(r'\bCopy\b', d) for d in derives)
            if not copy and name not in NOT_COPY:
                errors.append(f'{path.relative_to(ROOT)}:{no}: `{name}` must derive Copy')
        if not s.startswith('#['):
            derives = []
        code = line.split('//', 1)[0]
        if re.search(r'\bRange(?:Inclusive)?<', code):
            errors.append(f'{path.relative_to(ROOT)}:{no}: use Span/IdxSpan, not Range')


check_deps()
check_frame()
for e in errors:
    print(e, file=sys.stderr)
if errors:
    sys.exit(1)
print('lint: ok')
