"""Isolated Codex app-server integration, launched by the Rust bridge test."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

exe, bridge, profile, salt = sys.argv[1:]
with tempfile.TemporaryDirectory() as home:
    root = Path(home)
    config = (
        '[mcp_servers.sticky_tips]\n'
        f'command = {json.dumps(bridge, ensure_ascii=False)}\n'
        f'args = ["--profile","{profile}"]\n'
        f'env = {{ LOCALAPPDATA = "{salt}" }}\n'
    )
    (root / 'config.toml').write_text(config, encoding='utf8')
    with subprocess.Popen([exe, 'app-server'], cwd=root,
                          env={**os.environ, 'CODEX_HOME': home},
                          stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
                          text=True, encoding='utf8') as proc:
        def rpc(n, method, params):
            msg = dict(method=method, params=params)
            if n:
                msg['id'] = n
            print(json.dumps(msg), file=proc.stdin, flush=True)
            if n:
                for line in proc.stdout:
                    reply = json.loads(line)
                    if reply.get('id') == n:
                        if 'error' in reply:
                            raise RuntimeError(method, reply['error']['code'])
                        return reply['result']
                raise RuntimeError('app-server closed')

        try:
            rpc(1, 'initialize', {'clientInfo': {'name':'sticky_test','version':'1.0'},
                                  'capabilities': {'experimentalApi':True}})
            rpc(None, 'initialized', {})
            thread = rpc(2, 'thread/start', {'ephemeral':True, 'cwd':home})['thread']['id']
            def tool(n, name, args):
                value = rpc(n, 'mcpServer/tool/call', dict(threadId=thread,server='sticky_tips',
                                                           tool=name,arguments=args))
                assert not value.get('isError'), name
                return json.loads(value['content'][0]['text'])
            row = tool(3, 'tips_create', {'module':'todo','requestId':'test','data':{'title':'test'}})
            assert tool(4, 'tips_get', {'module':'todo','id':row['id']})['title'] == 'test'
            print('Codex create/get PASS')
        finally:
            proc.terminate()
