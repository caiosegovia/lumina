"""Check actual installed tools against the frozen repository payload."""
import hashlib,json,subprocess,sys
from pathlib import Path
sys.stdout.reconfigure(encoding="utf-8",errors="replace")
installed=Path(sys.argv[1]).resolve();output=Path(sys.argv[2]);source=Path("src-tauri/tools").resolve();tools=installed/"tools"
assert tools.is_dir()
files=[]
for path in sorted(source.rglob("*")):
 if not path.is_file():continue
 relative=path.relative_to(source);target=tools/relative
 assert target.is_file(),str(relative)
 with path.open("rb") as f:a=hashlib.file_digest(f,"sha256").hexdigest()
 with target.open("rb") as f:b=hashlib.file_digest(f,"sha256").hexdigest()
 assert a==b,str(relative)
 files.append({"path":relative.as_posix(),"sha256":a,"bytes":path.stat().st_size})
versions={}
for name,args in [("exiftool",["-ver"]),("ffmpeg",["-version"]),("ffprobe",["-version"])]:
 r=subprocess.run([str(tools/(name+".exe")),*args],capture_output=True,timeout=20)
 assert r.returncode==0
 versions[name]=r.stdout.decode("utf-8",errors="replace").splitlines()[0]
result={"passed":True,"filesVerified":len(files),"versions":versions,"files":files}
output.write_text(json.dumps(result,indent=2)+"\n",encoding="utf-8")
print(json.dumps({"passed":True,"filesVerified":len(files),"versions":versions}))
