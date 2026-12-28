"""Run the standalone site under its intended path on a private loopback port."""
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from tempfile import TemporaryDirectory
from threading import Thread
from functools import partial
import os, subprocess, sys

with TemporaryDirectory() as root:
    folder=Path(root,'turzx','konstruktor')
    folder.mkdir(parents=True)
    (folder/'index.html').write_bytes(Path(sys.argv[1]).read_bytes())
    handler=partial(SimpleHTTPRequestHandler,directory=root)
    with ThreadingHTTPServer(('127.0.0.1',0),handler) as server:
        worker=Thread(target=server.serve_forever,daemon=True)
        worker.start()
        try:
            url=f'http://127.0.0.1:{server.server_port}/turzx/konstruktor/'
            for test in ('tests/package.cjs','tests/generator.cjs','tests/gallery.cjs'):
                subprocess.run(['node',test,sys.argv[2]],check=True,
                               env={**os.environ,'EDITOR_URL':url,'REUSE_MP4':'1' if test.endswith('generator.cjs') else os.environ.get('REUSE_MP4','')})
        finally:
            server.shutdown()
            worker.join()
