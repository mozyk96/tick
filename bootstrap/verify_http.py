"""Run local HTTP/1.1, HTTPS, and server checks against the SDK probe."""

import argparse
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import os
from pathlib import Path
import select
import socket
import ssl
import subprocess
import sys
import tempfile
import time
from threading import Thread


class Handler(BaseHTTPRequestHandler):
    protocol_version = 'HTTP/1.1'
    batch_connections = set()
    redirect_port = None

    def log_message(self, *_):
        pass

    def do_PUT(self):
        received = self.rfile.read(int(self.headers['Content-Length']))
        self.send_response(204 if received == bytes(range(256)) * 500 else 400)
        self.end_headers()

    def do_HEAD(self):
        self.send_response(200)
        self.send_header('Content-Length', '120')
        self.end_headers()

    def do_GET(self):
        if self.path == '/slow':
            time.sleep(2)
        if self.path == '/redirect':
            self.send_response(302)
            self.send_header('Content-Type', 'text/html')
            self.send_header('Location', '/json')
            self.send_header('Content-Length', '0')
            self.end_headers()
            return
        if self.path == '/downgrade':
            self.send_response(302)
            self.send_header('Location', f'http://127.0.0.1:{self.redirect_port}/json')
            self.send_header('Content-Length', '0')
            self.end_headers()
            return
        if self.path == '/batch':
            self.batch_connections.add(self.client_address)
        self.send_response(200)
        self.send_header('Content-Type', 'application/json')
        if self.path == '/conflict':
            self.send_header('Content-Length', '7')
        self.send_header('Transfer-Encoding', 'chunked')
        self.end_headers()
        self.wfile.write(b'4\r\n{"x"\r\n3\r\n:1}\r\n0\r\nX-Result: ok\r\n\r\n')

    def do_POST(self):
        received = self.rfile.read(int(self.headers['Content-Length']))
        assert self.headers['Content-Type'] == 'application/json'
        self.send_response(201)
        self.send_header('Content-Length', str(len(received)))
        self.end_headers()
        self.wfile.write(received)


class LocalServer(ThreadingHTTPServer):
    def handle_error(self, request, client_address):
        if isinstance(sys.exception(), (BrokenPipeError, ConnectionResetError, ssl.SSLError)):
            return
        super().handle_error(request, client_address)


def boot_server(tls=None):
    server = LocalServer(('127.0.0.1', 0), Handler)
    if tls is not None:
        server.socket = tls.wrap_socket(server.socket, server_side=True)
    Thread(target=server.serve_forever, daemon=True).start()
    return server


def verify_tick_server(probe, env):
    with subprocess.Popen([*probe, 'server'], stdout=subprocess.PIPE, env=env) as server:
        try:
            ready, _, _ = select.select([server.stdout], [], [], 15)
            if not ready:
                raise RuntimeError('Tick HTTP server did not publish its listening port')
            port = int(server.stdout.readline().strip())
            with socket.create_connection(('127.0.0.1', port), timeout=3) as conn:
                conn.sendall(
                    b'POST /upload?q=x HTTP/1.1\r\nHost: localhost\r\n'
                    b'Transfer-Encoding: chunked\r\nExpect: 100-continue\r\n\r\n'
                )
                with conn.makefile('rb') as response:
                    assert response.readline() == b'HTTP/1.1 100 Continue\r\n'
                    assert response.readline() == b'\r\n'
                    conn.sendall(b'3;name="value"\r\nabc\r\n3\r\ndef\r\n0\r\nX-Trailer: yes\r\n\r\n')
                    result = response.read()
                assert result.startswith(b'HTTP/1.1 201 ') and result.endswith(b'\r\n\r\nabcdef'), result
            with socket.create_connection(('127.0.0.1', port), timeout=3) as conn:
                conn.sendall(
                    b'POST /upload HTTP/1.1\r\nHost: localhost\r\n'
                    b'Transfer-Encoding: chunked\r\nContent-Length: 1\r\n\r\n'
                )
                conn.shutdown(socket.SHUT_WR)
            with socket.create_connection(('127.0.0.1', port), timeout=3) as conn:
                conn.sendall(
                    b'POST /one HTTP/1.1\r\nHost: localhost\r\nContent-Length: 1\r\n\r\nx'
                    b'GET /two HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n'
                )
                with conn.makefile('rb') as response:
                    result = response.read()
                assert result.count(b'X-Test: ok\r\n') == 2, result
                assert b'Content-Length: 2\r\n\r\nokHTTP/1.1 200 ' in result, result
                assert result.endswith(b'\r\n\r\n0002\r\n\xff\0\r\n0001\r\n\0\r\n0\r\n\r\n'), result
            assert server.wait(timeout=15) == 0
        finally:
            if server.poll() is None:
                server.kill()


def verify_example(example, env, provider, base, stunnel=None, ca=None):
    """Run the actual example on both ends, optionally terminating TLS at stunnel."""
    with subprocess.Popen(example, stdout=subprocess.PIPE, env=env) as server:
        tunnel = None
        try:
            ready, _, _ = select.select([server.stdout], [], [], 15)
            if not ready:
                raise RuntimeError('example did not announce its port')
            port = int(server.stdout.readline())
            command = [*example, f'http://127.0.0.1:{port}/']
            if provider:
                command.append(provider)
            if stunnel:
                with socket.socket() as reservation:
                    reservation.bind(('127.0.0.1', 0))
                    secure = reservation.getsockname()[1]
                source = Path(__file__).resolve().parents[1] / 'examples' / 'https.conf'
                config = source.read_text().replace(':8080', f':{port}').replace(':8443', f':{secure}')
                (base / 'server.conf').write_text(config)
                tunnel = subprocess.Popen([stunnel, 'server.conf'], cwd=base, stderr=subprocess.PIPE)
                # A readiness TCP connect alone can consume a one-shot listener.
                # Wait for the provider's own startup event.
                import selectors
                with selectors.DefaultSelector() as events:
                    events.register(tunnel.stderr, selectors.EVENT_READ)
                    log = b''
                    while b'Configuration successful' not in log:
                        if not events.select(10):
                            raise RuntimeError(log)
                        chunk = os.read(tunnel.stderr.fileno(), 4096)
                        if not chunk:
                            raise RuntimeError(log)
                        log += chunk
                command = [*example, f'https://localhost:{secure}/', provider or 'curl', ca]
            data = subprocess.check_output(command, env=env, timeout=15)
            if data.strip() != b'Tick' or server.wait(timeout=10):
                raise AssertionError(data)
        finally:
            if server.poll() is None:
                server.kill()
            if tunnel:
                tunnel.terminate()
                tunnel.wait(timeout=10)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('probe', type=Path)
    parser.add_argument('--wine', type=Path)
    parser.add_argument('--curl', type=Path)
    parser.add_argument('--example', type=Path)
    parser.add_argument('--stunnel', type=Path)
    args = parser.parse_args()
    prefix = [str(args.wine.resolve())] if args.wine else []
    probe = [*prefix, str(args.probe.resolve())]
    env = dict(os.environ, NO_PROXY='localhost,127.0.0.1', no_proxy='localhost,127.0.0.1')

    def native_path(path):
        if path is None:
            return ''
        path = path.resolve()
        return 'Z:' + str(path).replace('/', '\\') if args.wine else str(path)

    def run(mode, url, cert=None, destination=None):
        command = [*probe, mode, url, native_path(cert), native_path(args.curl)]
        if destination is not None:
            command.append(native_path(destination))
        subprocess.run(command, env=env, check=True, timeout=15)

    with tempfile.TemporaryDirectory(prefix='tick-http-verify-') as temporary:
        base = Path(temporary)
        env['TMPDIR'] = native_path(base)
        env['TEMP'] = native_path(base)
        ca, ca_key = base / 'ca.pem', base / 'ca.key'
        cert, key, request = base / 'cert.pem', base / 'key.pem', base / 'request.pem'
        extensions = base / 'extensions.cnf'
        extensions.write_text(
            'basicConstraints=critical,CA:FALSE\nkeyUsage=critical,digitalSignature,keyEncipherment\n'
            'extendedKeyUsage=serverAuth\nsubjectAltName=DNS:localhost\n',
            encoding='ascii',
        )
        for command in [
            ['req', '-x509', '-newkey', 'rsa:2048', '-nodes', '-keyout', ca_key, '-out', ca,
             '-days', '1', '-subj', '/CN=Tick Test Root', '-addext', 'basicConstraints=critical,CA:TRUE',
             '-addext', 'keyUsage=critical,keyCertSign,cRLSign'],
            ['req', '-new', '-newkey', 'rsa:2048', '-nodes', '-keyout', key, '-out', request,
             '-subj', '/CN=localhost'],
            ['x509', '-req', '-in', request, '-CA', ca, '-CAkey', ca_key, '-CAcreateserial',
             '-days', '1', '-extfile', extensions, '-out', cert],
        ]:
            subprocess.run(['openssl', *command], check=True, stdout=subprocess.DEVNULL,
                           stderr=subprocess.DEVNULL)
        tls = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
        tls.load_cert_chain(cert, key)
        with boot_server() as plain, boot_server(tls) as secure:
            Handler.redirect_port = plain.server_port
            plain_url = f'http://127.0.0.1:{plain.server_port}'
            secure_url = f'https://localhost:{secure.server_port}'
            try:
                run('get', plain_url + '/json')
                run('head', plain_url + '/json')
                run('redirect', plain_url + '/redirect')
                run('timeout', plain_url + '/slow')
                run('conflict', plain_url + '/conflict')
                upload = base / 'binary.dat'
                upload.write_bytes(bytes(range(256)) * 500)
                run('upload', plain_url + '/put', destination=upload)
                run('post', plain_url + '/post')
                run('batch', plain_url + '/batch')
                assert len(Handler.batch_connections) == 1, Handler.batch_connections
                output = base / 'download.json'
                run('download', plain_url + '/json', destination=output)
                assert output.read_bytes() == b'{"x":1}'
                run('trust', secure_url + '/json', ca)
                run('reject', secure_url + '/json')
                run('reject', f'https://127.0.0.1:{secure.server_port}/json', ca)
                run('downgrade', secure_url + '/downgrade', ca)
            finally:
                plain.shutdown()
                secure.shutdown()
            if args.example:
                example = [*prefix, str(args.example.resolve())]
                verify_example(example, env, native_path(args.curl), base)
                if args.stunnel:
                    verify_example(example, env, native_path(args.curl), base,
                                   args.stunnel.resolve(), native_path(ca))
                    print('Tick HTTPS example passed through stunnel')
            assert not list(base.glob('tick-http-*')), 'leaked HTTP scratch directory'

    verify_tick_server(probe, env)
    print('HTTP client, TLS validation, and HTTP/1.1 server checks passed')


if __name__ == '__main__':
    main()
