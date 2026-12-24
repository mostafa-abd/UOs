import http.server
class H(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        self.send_response(200); self.send_header('content-type', 'text/html')
        if self.path == '/set': self.send_header('set-cookie', 'signed=in; Max-Age=99999; Path=/')
        self.end_headers(); self.wfile.write(b'<title>Local</title><h1>Local page</h1>')
    def log_message(self, *a): pass
http.server.HTTPServer(('127.0.0.1', 8155), H).serve_forever()
