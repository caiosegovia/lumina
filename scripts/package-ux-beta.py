"""Package beta.3 from the tested installed payload and explicit QA evidence."""
import hashlib
import json
import shutil
import subprocess
import sys
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
QA = ROOT / "artifacts/beta-0.30.0-beta.3"
VERSION = "0.30.0-beta.3"
OUT = ROOT / "artifacts/releases" / f"Lumina-{VERSION}-windows-x64"


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def read(path):
    return json.loads(path.read_text(encoding="utf-8-sig"))


def save(path, value):
    path.write_text(json.dumps(value, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


assert read(ROOT / "package.json")["version"] == VERSION
assert read(ROOT / "src-tauri/tauri.conf.json")["version"] == "0.30.0-3"
assert "211 passed" in (QA / "frontend-final.log").read_text(encoding="utf-8")
assert "317 passed; 0 failed; 8 ignored" in (QA / "rust.log").read_text(encoding="utf-8")
assert "Finished" in (QA / "clippy.log").read_text(encoding="utf-8")
assert "error:" not in (QA / "clippy.log").read_text(encoding="utf-8")
assert not (QA / "format.log").read_text(encoding="utf-8").strip()
assert "found 0 vulnerabilities" in (QA / "audit.log").read_text(encoding="utf-8")
assert "Finished 2 bundles" in (QA / "release-build.log").read_text(encoding="utf-8")
ux = read(Path(sys.argv[1]))
assert ux["passed"] and not ux["errors"] and all(not a["violations"] for a in ux["audits"])
restart = read(Path(sys.argv[1]).parent / "restart-result.json")
assert restart["passed"] and restart["reopenedCatalog"]
installation = {phase: read(QA / "installation" / f"{phase}.json") for phase in
                ["clean", "uninstall-nsis", "install-msi", "uninstall-msi", "default-profile-preserved"]}
assert all(value["passed"] for value in installation.values())
tools = read(QA / "tools-nsis.json")
assert tools["passed"]
assert read(QA / "tools-msi.json")["passed"]
launcher = read(QA / "launcher-summary.json")
assert launcher["passed"]
payload = QA / "portable-candidate"
assert digest(payload / "lumina.exe") == installation["clean"]["exeSha256"] == ux["exeSha256"]
assert not OUT.exists(), "An existing release is never overwritten"
OUT.mkdir(parents=True)
for kind, name in [("nsis", "Lumina_0.30.0-3_x64-setup.exe"), ("msi", "Lumina_0.30.0-3_x64_en-US.msi")]:
    shutil.copy2(ROOT / "src-tauri/target/release/bundle" / kind / name, OUT / name)
shutil.copytree(payload, OUT / "Lumina-portable")
for source, target in [("beta-launcher.ps1", "Iniciar-teste.ps1"), ("beta-launcher.cmd", "Iniciar-teste.cmd"), ("beta-diagnostics.ps1", "Coletar-diagnostico.ps1")]:
    content = (ROOT / "scripts" / source).read_text(encoding="utf-8-sig").replace("0.30.0-beta.2", VERSION)
    (OUT / target).write_text(content, encoding="utf-8-sig" if target.endswith(".ps1") else "utf-8")
shutil.copy2(ROOT / "scripts/verify-beta-package.ps1", OUT / "Verificar-pacote.ps1")
for name in ["RELEASE-0.30-BETA.3.md", "VALIDATION-0.30-BETA.3.md", "THIRD-PARTY-NOTICES.md"]:
    shutil.copy2(ROOT / name, OUT / name)
(OUT / "LEIA-ME.txt").write_text(
    "Lumina 0.30.0-beta.3 — Windows x64\n\n"
    "Extraia a pasta inteira e abra Iniciar-teste.cmd para usar um perfil separado.\n"
    "Perfil: %LOCALAPPDATA%\\LuminaBetaTests\\0.30.0-beta.3\n"
    "Alternativa instalada: Lumina_0.30.0-3_x64-setup.exe.\n"
    "Siga VALIDATION-0.30-BETA.3.md. Use uma amostra e um destino de teste.\n"
    "WebView2 necessario; executaveis ainda sem assinatura Authenticode.\n"
    "Para conferir o pacote: powershell -NoProfile -ExecutionPolicy Bypass -File .\\Verificar-pacote.ps1\n"
    "O backup do catalogo nao inclui as fotos e videos.\n", encoding="utf-8-sig")
licenses = OUT / "THIRD-PARTY-LICENSES"
licenses.mkdir()
for module in ["react", "react-dom", "scheduler", "lucide-react", "@fontsource-variable/inter", "@tanstack/react-virtual", "@tanstack/virtual-core", "@tauri-apps/api", "@tauri-apps/plugin-dialog"]:
    for path in (ROOT / "node_modules" / module).glob("*LICENSE*"):
        if path.is_file():
            shutil.copy2(path, licenses / (module.replace("/", "_").replace("@", "") + "-" + path.name))
commit = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip()
save(OUT / "VALIDATION.json", {
    "version": VERSION, "commit": commit, "passed": True,
    "frontend": {"passed": 211, "files": 39}, "rust": {"passed": 317, "ignored": 8},
    "clippyWarningsDenied": True, "format": True, "productionDependencyVulnerabilities": 0,
    "nativeUx": {"checks": ux["checks"], "audits": ux["audits"], "geometry": ux["geometry"], "exeSha256": ux["exeSha256"], "installedRestart": restart},
    "installation": {"nsisCleanInstallAndUninstall": True, "msiInstallPayloadAndUninstall": True,
                     "msiPerUserQaContext": True, "defaultProfilePreserved": True,
                     "upgradeFromPreviousBetaRetested": False},
    "tools": {"filesVerified": tools["filesVerified"], "versions": tools["versions"]},
    "launcherAndDiagnostics": launcher,
    "pending": ["personal UX acceptance", "real Google account", "full library and endurance", "other Windows configurations", "code signing"]
})
entries = [{"path": p.relative_to(OUT).as_posix(), "bytes": p.stat().st_size, "sha256": digest(p)}
           for p in sorted(OUT.rglob("*")) if p.is_file()]
save(OUT / "MANIFEST.json", {"version": VERSION, "algorithm": "SHA256", "files": entries})
with (OUT / "SHA256SUMS.txt").open("w", encoding="utf-8", newline="\n") as stream:
    for path in sorted(p for p in OUT.rglob("*") if p.is_file() and p.name != "SHA256SUMS.txt"):
        stream.write(f"{digest(path)}  {path.relative_to(OUT).as_posix()}\n")
archive_path = OUT.parent / (OUT.name + ".zip")
assert not archive_path.exists()
with zipfile.ZipFile(archive_path, "w", zipfile.ZIP_DEFLATED, compresslevel=6) as archive:
    for path in sorted(OUT.rglob("*")):
        if path.is_file():
            archive.write(path, path.relative_to(OUT.parent).as_posix())
assets = [archive_path, OUT / "Lumina_0.30.0-3_x64-setup.exe", OUT / "Lumina_0.30.0-3_x64_en-US.msi"]
(OUT.parent / f"SHA256SUMS-{VERSION}.txt").write_text("".join(f"{digest(p)}  {p.name}\n" for p in assets), encoding="utf-8")
print(json.dumps({"passed": True, "archive": str(archive_path), "commit": commit}))
