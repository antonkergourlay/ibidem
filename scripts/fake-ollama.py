# Imitates Ollama to try the chat without a model. Usage: python3 scripts/fake-ollama.py 11999
import json, sys, time, re
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
LOG=sys.stderr
class H(BaseHTTPRequestHandler):
    protocol_version='HTTP/1.1'
    def log_message(self,*a): pass
    def j(self,o):
        b=json.dumps(o).encode(); self.send_response(200); self.send_header('content-length',str(len(b))); self.end_headers(); self.wfile.write(b)
    def do_GET(self):
        if self.path=='/api/version': return self.j({'version':'0.30.0'})
        return self.j({'models':[{'name':'qwen3.5:9b','size':6600000000},{'name':'gemma4:cloud','size':1}]})
    def line(self,o):
        b=(json.dumps(o)+'\n').encode(); self.wfile.write(b'%x\r\n'%len(b)+b+b'\r\n'); self.wfile.flush()
    def do_POST(self):
        body=json.loads(self.rfile.read(int(self.headers['content-length'])))
        LOG.write(json.dumps(body,ensure_ascii=False)+'\n'); LOG.flush()
        self.send_response(200); self.send_header('transfer-encoding','chunked'); self.end_headers()
        ms=body['messages']; u=max(i for i,m in enumerate(ms) if m['role']=='user'); q=ms[u]['content']; after=ms[u+1:]
        tools=[m for m in after if m['role']=='tool']
        def call(n,a): self.line({'message':{'role':'assistant','content':'','tool_calls':[{'function':{'name':n,'arguments':a}}]},'done':False})
        def say(t):
            for p in re.findall(r'\S+\s*',t): self.line({'message':{'role':'assistant','content':p},'done':False}); time.sleep(.03)
        time.sleep(.4)
        R=re.findall(r'^\[(M\d+)\]',tools[0]['content'],re.M) if tools else []
        if 'facture' in q.lower():
            if len(tools)==0: call('search_mail',{'words':'facture','from':'Free','order':'newest'})
            elif len(tools)==1: call('read_mail',{'mail':R[0]})
            else:
                eur=re.search(r'(\d+,\d+) ?(€|euros)',tools[-1]['content']).group(1)
                say(f'Ta dernière facture Free est de **{eur} €** [{R[0]}]. Elle est un peu plus élevée que la précédente [{R[1]}].')
        elif 'entretien' in q.lower() or 'mem' in q.lower():
            if len(tools)==0: call('search_mail',{'words':'stage mem'})
            else: say(f'Voici où vous en êtes :\n\n- Lucie propose un entretien le jeudi à 14 h [{R[0]}]\n- Tu as confirmé le lendemain [{R[1]}]')
        else: say('Je peux chercher dans tes mails.')
        self.line({'message':{'role':'assistant','content':''},'done':True,'done_reason':'stop'}); self.wfile.write(b'0\r\n\r\n'); self.wfile.flush()
ThreadingHTTPServer(('127.0.0.1',int(sys.argv[1])),H).serve_forever()
