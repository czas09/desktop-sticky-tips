"""本机 Windows Codex CLI 集成测试，仅使用合成数据和回环服务。"""
import json, os, pathlib, subprocess, threading
from http.server import BaseHTTPRequestHandler,ThreadingHTTPServer
class Mock(BaseHTTPRequestHandler):
    def log_message(self,*args):
        pass
    def do_POST(self):
        body=self.rfile.read(int(self.headers.get('Content-Length','0')))
        item={'type':'message','role':'assistant','id':'msg_123','status':'completed','content':[{'type':'output_text','text':'mock disk report: build_cache +6 GiB','annotations':[]}]}
        response={'id':'resp_123','object':'response','model':'gpt-5.4','status':'completed','output':[item],'usage':{'input_tokens':100,'output_tokens':10,'total_tokens':110}}
        events=[('response.created',dict(response={**response,'status':'in_progress','output':[]})),('response.output_item.added',dict(output_index=0,item={**item,'content':[],'status':'in_progress'})),('response.output_text.delta',dict(item_id=item['id'],content_index=0,output_index=0,delta=item['content'][0]['text'])),('response.output_item.done',dict(output_index=0,item=item)),('response.completed',dict(response=response))]
        buf=''.join('event: '+name+'\ndata: '+json.dumps({'type':name,'sequence_number':i,**ev})+'\n\n' for i,(name,ev) in enumerate(events)).encode()
        self.send_response(200)
        self.send_header('Content-Type','text/event-stream')
        self.send_header('Content-Length',str(len(buf)))
        self.end_headers()
        self.wfile.write(buf)
        print('Mock provider received POST',self.path,'bytes',len(body))
srv=ThreadingHTTPServer(('127.0.0.1',0),Mock)
threading.Thread(target=srv.serve_forever,daemon=True).start()
try:
    subprocess.run(['cargo','test','--release','--locked','--bin','desktop-sticky-tips',
                    'disk::','--','--include-ignored'],check=True,
                   cwd=pathlib.Path(__file__).resolve().parents[1]/'src-tauri',
                   env={**os.environ,'STICKY_DISK_TEST_PORT':str(srv.server_port)})
finally:
    srv.shutdown()
