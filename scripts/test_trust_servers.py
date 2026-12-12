#!/usr/bin/env python3
"""The web view probes' TLS server answers a request while another connection
stays open without a handshake (`trust_servers.TlsServer`): with the listening
socket wrapped, one such connection held every later one, and the probe's
certificate error never came (web-view-unaccelerated, Dec 7)."""
import pathlib
import socket
import ssl
import sys
import unittest
import urllib.parse

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import trust_servers  # noqa: E402


class Https(unittest.TestCase):
    def setUp(self):
        self.server, url = trust_servers.https()
        self.port = urllib.parse.urlparse(url).port

    def tearDown(self):
        self.server.shutdown()

    def get(self):
        context = ssl.create_default_context()
        context.check_hostname, context.verify_mode = False, ssl.CERT_NONE
        with socket.create_connection(("127.0.0.1", self.port), timeout=5) as raw, \
                context.wrap_socket(raw) as tls:
            tls.sendall(b"GET /after HTTP/1.0\r\n\r\n")
            return tls.recv(64)

    def test_answers_past_a_connection_that_never_shakes_hands(self):
        with socket.create_connection(("127.0.0.1", self.port)):
            self.assertTrue(self.get().startswith(b"HTTP/1.0 200"))
        self.assertIn("/after", self.server.paths)

    def test_an_idle_connection_is_let_go(self):
        self.server.handshake_seconds = .3
        with socket.create_connection(("127.0.0.1", self.port), timeout=5) as idle:
            self.assertEqual(idle.recv(1), b"")  # closed by the server, not left waiting
        self.assertTrue(self.get().startswith(b"HTTP/1.0 200"))

    def test_answers_after_a_client_refuses_the_certificate(self):
        with socket.create_connection(("127.0.0.1", self.port), timeout=5) as raw:
            with self.assertRaises(ssl.SSLCertVerificationError):
                ssl.create_default_context().wrap_socket(raw, server_hostname="127.0.0.1")
        self.assertTrue(self.get().startswith(b"HTTP/1.0 200"))

    def test_each_connection_says_what_it_came_to(self):
        with socket.create_connection(("127.0.0.1", self.port), timeout=5) as raw:
            with self.assertRaises(ssl.SSLCertVerificationError):
                ssl.create_default_context().wrap_socket(raw, server_hostname="127.0.0.1")
        self.get()
        # Each on its own thread: the refusal may be told after the next connection.
        said = sorted(line.split(" ", 1)[1].split(":")[0] for line in self.server.connections)
        self.assertEqual(said, ["connected", "connected", "refused", "shook hands"])


if __name__ == "__main__":
    unittest.main()
