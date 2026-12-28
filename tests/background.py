"""Offline Windows smoke test. Separate profile, no USB, no desktop capture."""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import threading
import time


def check(exe, profile, codec, fps, effect, output):
    env = dict(os.environ, LOCALAPPDATA=str(profile))
    with subprocess.Popen([exe, '--stream', codec, str(fps)], env=env,
                          stdin=subprocess.PIPE, stdout=subprocess.PIPE) as process:
        def read():
            header = process.stdout.read(4)
            assert len(header) == 4, 'Encoder did not return a packet'
            size = int.from_bytes(header, 'little')
            assert 0 < size <= 1048576
            packet = process.stdout.read(size)
            assert len(packet) == size
            return packet

        guard = threading.Timer(45, process.kill)
        guard.start()
        try:
            info = json.loads(read())
            print(effect, info)
            assert info['cached'] == (effect != 'movie'), 'Expected reuse on second launch'
            assert 0 < info['fps'] <= fps
            with output.open('xb') as stream:
                for i in range(60):
                    data = dict(time='12:34:11', date='28.12.2026', cpu=45+i%31,
                                gpu=dict(name='GPU',load=(i*8)%100,temp=65,memory=[10,20]),
                                memory=[32,96],down=i,up=0)
                    snapshot = [1 if i < 40 else 2, 20 <= i < 40, i >= 50, 250, data, False, effect]
                    msg = json.dumps(snapshot).encode() if i%5 == 0 else b''
                    process.stdin.write(len(msg).to_bytes(4, 'little')+msg)
                    process.stdin.flush()
                    packet = read()
                    assert packet.startswith((b'\x00\x00\x01',b'\x00\x00\x00\x01'))
                    stream.write(packet)
                    time.sleep(.007)
            process.stdin.close()
            assert process.wait(timeout=5) == 0
        finally:
            guard.cancel()
            if process.poll() is None:
                process.kill()


if __name__ == '__main__':
    args = argparse.ArgumentParser()
    args.add_argument('encoder',type=Path)
    args.add_argument('clip',type=Path)
    args.add_argument('out',type=Path)
    modes = args.add_mutually_exclusive_group()
    modes.add_argument('--gpu',action='store_true')
    modes.add_argument('--vendor', choices=['amd','intel','nvidia'])
    a = args.parse_args()
    a.out.mkdir(exist_ok=False)
    with tempfile.TemporaryDirectory() as work:
        root = Path(work)
        directory = root/'CJGUN'/'Display'
        directory.mkdir(parents=True)
        shutil.copyfile(a.clip, directory/'background.mp4')
        for effect in ('movie','aurora','contour'):
            codec = a.vendor or ('gpu' if a.gpu else 'cpu')
            check(a.encoder.resolve(),root,codec,15 if codec == 'cpu' else 30,
                  effect,a.out/(effect+'.h264'))
