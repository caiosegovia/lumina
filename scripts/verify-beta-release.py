"""Verify the completed release, source freeze and verifier rejection cases."""
import hashlib
import json
import shutil
import subprocess
import sys
import zipfile
from pathlib import Path
from datetime import datetime, timezone

sys.stdout.reconfigure(encoding="utf-8", errors="replace")
root = Path(__file__).resolve().parent.parent
qa = root / "artifacts/beta-0.30.0-beta.2"
result = json.loads((qa / "package-result.json").read_text(encoding="utf-8"))
package = Path(result["directory"])
archive = Path(result["archive"])
assert package.is_relative_to(root / "artifacts/releases") and archive.is_relative_to(root / "artifacts/releases")


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def check(folder, success):
    process = subprocess.run(["powershell.exe", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", str(folder / "Verificar-pacote.ps1")], capture_output=True, timeout=120)
    assert (process.returncode == 0) == success, process.stdout.decode(errors="replace") + process.stderr.decode(errors="replace")


check(package, True)
assert digest(archive) == result["sha256"]
assert archive.with_name(archive.name + ".sha256").read_text(encoding="utf-8").split()[0] == result["sha256"]
with zipfile.ZipFile(archive) as zipped:
    assert zipped.testzip() is None
    expected = {p.relative_to(package.parent).as_posix(): p for p in package.rglob("*") if p.is_file()}
    assert set(zipped.namelist()) == set(expected)
    for name, path in expected.items():
        with zipped.open(name) as stream:
            assert hashlib.file_digest(stream, "sha256").hexdigest() == digest(path), "ZIP differs from validated directory"
source = json.loads((package / "SOURCE-MANIFEST.json").read_text(encoding="utf-8"))
with zipfile.ZipFile(package / "source-snapshot.zip") as zipped:
    assert set(zipped.namelist()) == {e["path"] for e in source["files"]}
    for entry in source["files"]:
        path = root / entry["path"]
        assert path.resolve().is_relative_to(root)
        assert digest(path) == entry["sha256"], "Working source changed after freeze"
        with zipped.open(entry["path"]) as stream:
            assert hashlib.file_digest(stream, "sha256").hexdigest() == entry["sha256"]
assert not any(p.name.endswith((".sqlite", ".private.json")) or "profile" in p.parts or p.suffix.lower() in {".jpg", ".jpeg", ".dng", ".cr2", ".mp4"} for p in package.rglob("*")), "Private data found in package"

# Small disposable package: corruption, an extra file, and path traversal must fail.
negative = qa / ("verifier-" + datetime.now(timezone.utc).strftime("%Y%m%d%H%M%S"))
negative.mkdir()
shutil.copy2(package / "Verificar-pacote.ps1", negative / "Verificar-pacote.ps1")
(negative / "payload.txt").write_text("original", encoding="utf-8")
entries = [{"path": p.name, "bytes": p.stat().st_size, "sha256": digest(p)} for p in negative.iterdir() if p.is_file()]
(negative / "MANIFEST.json").write_text(json.dumps({"version": "test", "files": entries}), encoding="utf-8")
(negative / "SHA256SUMS.txt").write_text("".join(f"{digest(p)}  {p.name}\n" for p in sorted(negative.iterdir()) if p.is_file() and p.name != "SHA256SUMS.txt"), encoding="utf-8")
check(negative, True)
(negative / "payload.txt").write_text("modified", encoding="utf-8")
check(negative, False)
(negative / "payload.txt").write_text("original", encoding="utf-8")
(negative / "extra.txt").write_text("unexpected", encoding="utf-8")
check(negative, False)
outside = qa / "verifier-boundary.txt"
outside.write_text("outside", encoding="utf-8")
(negative / "MANIFEST.json").write_text(json.dumps({"version": "test", "files": [{"path": "../verifier-boundary.txt", "bytes": outside.stat().st_size, "sha256": digest(outside)}]}), encoding="utf-8")
check(negative, False)

sample = root / "artifacts/beta-private-validation/sample-manifest.private.json"
if sample.exists():
    files = json.loads(sample.read_text(encoding="utf-8"))["files"]
    for entry in files:
        assert digest(Path(entry["path"])) == entry["sha256"], "Original media changed"
        assert digest(Path(entry["copy"])) == entry["sha256"], "Staged media changed"
report = {"passed": True, "packageHashes": True, "archiveIntegrity": True, "frozenSourceMatches": True, "noPrivateMediaOrProfiles": True, "verifierRejectsCorruptionExtrasTraversal": True, "originalMediaFinalHashCheck": sample.exists(), "sha256": result["sha256"]}
(qa / "package-verification.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
print(json.dumps(report))
