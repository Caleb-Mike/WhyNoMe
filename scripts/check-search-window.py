#!/usr/bin/env python3
"""Manual GPUI search regression under niri; no keyboard injection or permissions required."""
import json, os, struct, subprocess, tempfile, time
from pathlib import Path

def windows():
    return json.loads(subprocess.check_output(['niri', 'msg', '--json', 'windows'], text=True))
def wait_for(fn):
    for _ in range(160):
        result = fn()
        if result: return result
        time.sleep(.03)
    raise RuntimeError('timeout')

with tempfile.TemporaryDirectory(prefix='whynome-search-') as directory:
    root = Path(directory)
    (root / 'config.toml').write_text('schema_version=1\nhold_ms=100\ntrigger="auto"\n')
    args = ['target/debug/whynome', '--config-dir', directory, 'search']
    previous = next((w['id'] for w in windows() if w['is_focused']), None)
    with (root / 'window.log').open('w') as log:
        process = subprocess.Popen(args + ['kitty 新建标签页'], stdout=log, stderr=log)
        def own(): return next((w for w in windows() if w.get('pid') == process.pid), None)
        def result_count(n):
            window = own()
            return window if window and f' · {n} 条' in window['title'] else None
        try:
            first = wait_for(lambda: result_count(1))
            assert first['app_id'] == 'io.whynome.WhyNoMe.Search' and first['is_focused']
            print('PASS: application + Chinese action search found kitty new tab', flush=True)
            if previous:
                subprocess.run(['niri', 'msg', 'action', 'focus-window', '--id', str(previous)], check=True)
            subprocess.run(args + ['t + SHIFT + control'], check=True, timeout=3)
            reverse = wait_for(lambda: result_count(1))
            assert reverse['id'] == first['id']
            wait_for(lambda: own() if own() and own()['is_focused'] else None)
            print('PASS: reverse chord search reused and focused the same window', flush=True)
            subprocess.run(args + ['不存在的动作'], check=True, timeout=3)
            wait_for(lambda: result_count(0))
            subprocess.run(args + ['kitty'], check=True, timeout=3)
            wait_for(lambda: result_count(3))
            print('PASS: empty results recover and application search spans the whole catalog', flush=True)
            subprocess.run(args + ['--record'], check=True, timeout=3)
            recording = wait_for(lambda: own() if own() and '按键录入中（已接管）' in own()['title'] else None)
            assert recording['id'] == first['id']
            subprocess.run(args + ['kitty 新建标签页'], check=True, timeout=3)
            wait_for(lambda: result_count(1) if own() and '录入中' not in own()['title'] else None)
            print('PASS: Wayland accepted scoped shortcut inhibition; returning to text search released capture', flush=True)
            fifo = root / 'test-keyboard'
            os.mkfifo(fifo)
            fd = os.open(fifo, os.O_RDWR | os.O_NONBLOCK)
            with (root / 'watch.log').open('w') as watch_log:
                watcher = subprocess.Popen(['target/debug/whynome', '--config-dir', directory, 'watch', '--device', str(fifo)], stdout=watch_log, stderr=watch_log)
                try:
                    wait_for(lambda: '正在被动监听 1 个键盘' in (root / 'watch.log').read_text())
                    os.write(fd, struct.pack('llHHi', 0, 0, 1, 29, 1))
                    time.sleep(.4)
                    assert not any(w.get('app_id') == 'io.whynome.WhyNoMe' for w in windows())
                    assert watcher.poll() is None
                    os.write(fd, struct.pack('llHHi', 0, 0, 1, 29, 0))
                    print('PASS: holding a modifier while querying did not open a second overlay', flush=True)
                finally:
                    watcher.terminate()
                    watcher.wait(timeout=5)
                    os.close(fd)
            subprocess.run(args + ['--record'], check=True, timeout=3)
            wait_for(lambda: own() if own() and '按键录入中（已接管）' in own()['title'] else None)
            subprocess.run(args + ['--toggle'], check=True, timeout=3)
            assert process.wait(timeout=5) == 0
            assert not (root / 'search.sock').exists()
            print('PASS: closing while recording released inhibition, removed its socket and exited cleanly', flush=True)
        finally:
            if process.poll() is None:
                process.terminate()
                process.wait(timeout=5)
