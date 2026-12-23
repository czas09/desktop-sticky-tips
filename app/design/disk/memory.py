"""在仓库根目录运行 python app/design/disk/memory.py。依赖 rustc、psutil。"""
from datetime import datetime
from pathlib import Path
import platform
import subprocess
import tempfile

import psutil


def compare(exe, mode):
    with subprocess.Popen([exe, mode], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          text=True) as child:
        proc = psutil.Process(child.pid)
        for stage in ("before", "after"):
            label, count = child.stdout.readline().split()
            assert label == stage
            print(mode, stage, count, proc.memory_info().private, flush=True)
            child.stdin.write("\n")
            child.stdin.flush()
        assert child.wait() == 0


print(datetime.now().astimezone().isoformat(), platform.platform(),
      platform.python_version(), psutil.__version__, flush=True)
subprocess.run(["rustc", "-V"], check=True)
with tempfile.TemporaryDirectory() as tmp:
    program = Path(tmp) / "memory.exe"
    subprocess.run(["rustc", "-O", Path(__file__).with_suffix(".rs"), "-o", program], check=True)
    print("mode stage retained private_bytes")
    for _ in range(3):
        compare(program, "all")
        compare(program, "top")
