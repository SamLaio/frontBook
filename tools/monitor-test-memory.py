import json,sys,time
from pathlib import Path
import psutil
pid=int(sys.argv[1]);output=Path(sys.argv[2]);peak=0;samples=0
while True:
 try:
  root=psutil.Process(pid)
  processes=[root]+root.children(recursive=True)
  memory=0
  for p in processes:
   try:memory+=p.memory_info().rss
   except (psutil.NoSuchProcess,psutil.AccessDenied):pass
  peak=max(peak,memory);samples+=1
 except psutil.NoSuchProcess:break
 except psutil.AccessDenied:break
 time.sleep(0.1)
output.write_text(json.dumps({'sampled_peak_rss_bytes':peak,'samples':samples,'interval_ms':100}),encoding='utf-8')
