"""Assemble the validated private beta. Never package runtime profiles or real media."""
import hashlib
import json
import re
import shutil
import subprocess
import sys
import zipfile
from datetime import datetime, timezone
from pathlib import Path

sys.stdout.reconfigure(encoding="utf-8", errors="replace")
ROOT = Path(__file__).resolve().parent.parent
QA = ROOT / "artifacts/beta-0.30.0-beta.2"
VERSION = "0.30.0-beta.2"
OUT = ROOT / "artifacts/releases" / f"Lumina-{VERSION}-windows-x64"
ARCHIVE = OUT.with_name(OUT.name + ".zip")


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def read_json(path):
    return json.loads(path.read_text(encoding="utf-8-sig"))


def save(path, value):
    path.write_text(json.dumps(value, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


def passed(path):
    data = read_json(path)
    assert data.get("passed") is True, path.name
    return data


def native_report(name):
    lines = (QA / name).read_text(encoding="utf-8-sig").splitlines()
    report = next(json.loads(line) for line in reversed(lines) if line.startswith('{"passed":'))
    assert report["passed"]
    return passed(Path(report["result"])) if isinstance(report["result"], str) else report["result"]


assert VERSION == read_json(ROOT / "package.json")["version"]
assert read_json(ROOT / "src-tauri/tauri.conf.json")["version"] == "0.30.0-2"
assert re.search(r"38 passed.*?205 passed", (QA / "frontend.log").read_text(encoding="utf-8"), re.S)
assert "315 passed; 0 failed; 8 ignored" in (QA / "rust.log").read_text(encoding="utf-8")
assert "Finished" in (QA / "clippy.log").read_text(encoding="utf-8")
assert "error:" not in (QA / "clippy.log").read_text(encoding="utf-8")
assert not (QA / "format.log").read_text(encoding="utf-8").strip()
assert "found 0 vulnerabilities" in (QA / "audit.log").read_text(encoding="utf-8")
assert "Built application" in (QA / "release-build.log").read_text(encoding="utf-8")
curation, restore, lifecycle = [native_report(n) for n in ["curation-installed.log", "restore-installed.log", "lifecycle-installed.log"]]
audits = curation["audits"] + restore["audits"]
assert len(audits) == 32 and all(not a["violations"] for a in audits)
assert all(r["passed"] and not r["errors"] for r in [curation, restore, lifecycle])
legacy = (QA / "legacy-installed.log").read_text(encoding="utf-8")
assert "PASS 50 real catalog searches" in legacy and "PASS packaged viewer" in legacy
media = passed(QA / "real-media-summary.json")
viewers = passed(QA / "real-viewers-summary.json")
launcher = passed(QA / "launcher-summary.json")
tools = {name: passed(QA / f"tools-{name}.json") for name in ["nsis", "msi"]}
installation = {}
for phase in ["preflight", "baseline", "upgrade", "updated-catalog", "reinstall", "reinstalled-catalog", "uninstall-nsis", "install-msi", "msi-catalog", "uninstall-msi", "default-profile-preserved"]:
    installation[phase] = passed(QA / "installation" / (phase + ".json"))
signatures = read_json(QA / "signatures.json")
assert len(signatures) == 3 and all(s["status"] == "NotSigned" for s in signatures)
assert digest(QA / "portable-candidate/Lumina.exe") == installation["upgrade"]["exeSha256"]
assert installation["install-msi"]["payloadMatches"]
assert not OUT.exists() and not ARCHIVE.exists(), "Choose a fresh output; an existing release is never overwritten"
OUT.mkdir(parents=True)

for kind, name in [("nsis", "Lumina_0.30.0-2_x64-setup.exe"), ("msi", "Lumina_0.30.0-2_x64_en-US.msi")]:
    shutil.copy2(ROOT / "src-tauri/target/release/bundle" / kind / name, OUT / name)
shutil.copytree(QA / "portable-candidate", OUT / "Lumina-portable")
for source, destination in [("beta-launcher.ps1", "Iniciar-teste.ps1"), ("beta-launcher.cmd", "Iniciar-teste.cmd"), ("beta-diagnostics.ps1", "Coletar-diagnostico.ps1")]:
    shutil.copy2(ROOT / "scripts" / source, OUT / destination)
for name in ["RELEASE-0.30-BETA.2.md", "VALIDATION-0.30-BETA.2.md"]:
    shutil.copy2(ROOT / name, OUT / name)

(OUT / "LEIA-ME.txt").write_text(
    "Lumina 0.30.0-beta.2 — beta privada local para Windows x64\n\n"
    "1. Extraia a pasta inteira.\n"
    "2. Confira a integridade: powershell -NoProfile -ExecutionPolicy Bypass -File .\\Verificar-pacote.ps1\n"
    "3. Abra Iniciar-teste.cmd para usar um perfil separado do habitual.\n"
    "   Dados: %LOCALAPPDATA%\\LuminaBetaTests\\0.30.0-beta.2\n"
    "4. Comece por uma amostra e uma pasta de acervo exclusiva para testes.\n"
    "5. Siga VALIDATION-0.30-BETA.2.md e registre o aceite pessoal.\n\n"
    "Alternativa instalada: Lumina_0.30.0-2_x64-setup.exe (usuario atual).\n"
    "O MSI conserva o escopo padrao de maquina e pode exigir administracao.\n"
    "Instaladores e executavel nao possuem assinatura Authenticode. WebView2 e necessario.\n"
    "As fontes originais sao somente leitura. Backup do catalogo nao inclui fotos/videos.\n"
    "Google real, acervo completo e uso prolongado ainda exigem homologacao.\n"
    "Coletar-diagnostico.ps1 inclui apenas logs permitidos do perfil separado; revise-os antes de compartilhar.\n"
    "VALIDATION.json resume os testes. source-snapshot.zip e SOURCE-MANIFEST.json identificam as fontes.\n",
    encoding="utf-8-sig")

shutil.copy2(ROOT / "scripts/verify-beta-package.ps1", OUT / "Verificar-pacote.ps1")

# Explicit source roots only. No generated output, arbitrary workspace files or personal QA data.
source_files = set()
for directory in ["src", "src-tauri/src", "src-tauri/tools", "src-tauri/icons", "src-tauri/capabilities", "src-tauri/tests/fixtures"]:
    source_files.update(p for p in (ROOT / directory).rglob("*") if p.is_file())
for name in ["package.json", "package-lock.json", "index.html", "tsconfig.json", "tsconfig.node.json", "vite.config.ts", "src-tauri/Cargo.toml", "src-tauri/Cargo.lock", "src-tauri/build.rs", "src-tauri/tauri.conf.json", "README.md", "RELEASE-0.30-BETA.2.md", "VALIDATION-0.30-BETA.2.md", ".gitignore"]:
    source_files.add(ROOT / name)
for pattern in ["smoke-*.mjs", "beta-*", "test-beta-installation.ps1", "verify-beta-*.py", "verify-beta-*.ps1", "package-beta.py", "create-media-test-cases.py", "test-generated-media.py"]:
    source_files.update(p for p in (ROOT / "scripts").glob(pattern) if p.is_file())
source_entries = []
with zipfile.ZipFile(OUT / "source-snapshot.zip", "w", zipfile.ZIP_DEFLATED, compresslevel=6) as archive:
    for path in sorted(source_files):
        relative = path.relative_to(ROOT).as_posix()
        assert path.is_file() and not path.is_symlink(), relative
        assert not any(part in {"artifacts", "outputs", "node_modules", "target", ".git", "__pycache__", ".lumina"} for part in path.relative_to(ROOT).parts)
        assert not path.name.startswith('.env') and path.suffix not in {".sqlite", ".log", ".pem", ".key", ".pyc"}
        entry = {"path": relative, "bytes": path.stat().st_size, "sha256": digest(path)}
        archive.write(path, relative)
        assert digest(path) == entry["sha256"], "Sources changed during freeze"
        source_entries.append(entry)
save(OUT / "SOURCE-MANIFEST.json", {"version": VERSION, "kind": "workspace-snapshot", "baseCommit": subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip(), "branch": subprocess.check_output(["git", "branch", "--show-current"], cwd=ROOT, text=True).strip(), "files": source_entries})

licenses = OUT / "THIRD-PARTY-LICENSES"
licenses.mkdir()
for module in ["react", "react-dom", "scheduler", "lucide-react", "@fontsource-variable/inter", "@tanstack/react-virtual", "@tanstack/virtual-core", "@tauri-apps/api", "@tauri-apps/plugin-dialog"]:
    for path in (ROOT / "node_modules" / module).glob("*LICENSE*"):
        if path.is_file():
            shutil.copy2(path, licenses / (module.replace('/', '_').replace('@', '') + '-' + path.name))
(licenses / "LEIA-ME.txt").write_text("Licencas de ExifTool, Perl, FFmpeg e dependencias acompanham Lumina-portable/tools. As dependencias Rust estao identificadas no Cargo.lock do snapshot.\n", encoding="utf-8")

save(OUT / "VALIDATION.json", {
    "version": VERSION, "createdAt": datetime.now(timezone.utc).isoformat(), "passed": True,
    "scope": "Private local beta; personal acceptance pending", "frontend": {"passed": 205, "files": 38},
    "rust": {"passed": 315, "failed": 0, "ignored": 8}, "clippy": True, "format": True, "npmAuditVulnerabilities": 0,
    "nativeRelease": {"curation": True, "restoreAfterRestart": True, "legacySearches": 50, "accessibilityAudits": 32, "accessibilityViolations": 0, "desktopLifecycle": {k: v for k, v in lifecycle.items() if k != "errors"}},
    "realMedia": media, "realViewers": viewers, "launcherAndDiagnostics": launcher,
    "installation": {"baseline": "0.30.0-beta.1", "nsisCleanInstallUpgradeUninstallReinstall": True, "msiInstallOpenUninstall": True, "msiTestContext": "ALLUSERS=2 MSIINSTALLPERUSER=1; reused remembered QA installation directory", "msiDefaultMachineScopeTested": False, "catalogsPreserved": True, "defaultProfilePreserved": True, "executables": {k: {field: installation[k][field] for field in ["exeSha256", "productVersion", "fileVersion"]} for k in ["baseline", "upgrade", "reinstall", "install-msi"]}},
    "installedTools": {k: {field: tools[k][field] for field in ["filesVerified", "versions"]} for k in tools},
    "authenticode": signatures,
    "pending": ["personal visual and operational acceptance", "real Google account", "full 1 TB library and endurance", "machine without WebView2", "default machine-wide MSI installation", "visual Windows toast", "real high-contrast and 125/150 percent display scaling", "code signing and public distribution"],
    "privacy": "No real media, catalog, screenshots, original filenames, locations, private paths or credentials included"
})

entries = [{"path": p.relative_to(OUT).as_posix(), "bytes": p.stat().st_size, "sha256": digest(p)} for p in sorted(OUT.rglob("*")) if p.is_file()]
save(OUT / "MANIFEST.json", {"version": VERSION, "algorithm": "SHA256", "files": entries})
with (OUT / "SHA256SUMS.txt").open("w", encoding="utf-8", newline="\n") as stream:
    for path in sorted(p for p in OUT.rglob("*") if p.is_file() and p.name != "SHA256SUMS.txt"):
        stream.write(f"{digest(path)}  {path.relative_to(OUT).as_posix()}\n")
with zipfile.ZipFile(ARCHIVE, "w", zipfile.ZIP_DEFLATED, compresslevel=6) as archive:
    for path in sorted(OUT.rglob("*")):
        if path.is_file():
            archive.write(path, path.relative_to(OUT.parent).as_posix())
archive_hash = digest(ARCHIVE)
ARCHIVE.with_name(ARCHIVE.name + ".sha256").write_text(f"{archive_hash}  {ARCHIVE.name}\n", encoding="utf-8")
result = {"passed": True, "directory": str(OUT), "archive": str(ARCHIVE), "sha256": archive_hash, "bytes": ARCHIVE.stat().st_size, "sourceFiles": len(source_entries), "payloadFiles": len(entries)}
save(QA / "package-result.json", result)
print(json.dumps(result, ensure_ascii=False))
