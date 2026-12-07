"""Create private, isolated media fixtures from an authorized local inventory.

Every write is confined to a fresh directory under artifacts/media-test-cases.
Original sample files are read only. Exact-equivalence classes and capture
relationships are declared by construction, independently of detector output.
"""
from __future__ import annotations

import argparse
from collections import defaultdict
from datetime import datetime, timezone
import hashlib
import importlib.util
import json
from pathlib import Path
import shutil
import sys
import uuid

sys.dont_write_bytecode = True
spec = importlib.util.spec_from_file_location("media_diagnostic", Path(__file__).with_name("inspect-media-sample.py"))
diagnostic = importlib.util.module_from_spec(spec)
spec.loader.exec_module(diagnostic)
REPO, ARTIFACTS, run_tool, save, value = diagnostic.REPO, diagnostic.ARTIFACTS, diagnostic.run_tool, diagnostic.save, diagnostic.value


def sha(path):
    with Path(path).open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def build(inventory_path):
    inventory_path = inventory_path.resolve(strict=True)
    if not inventory_path.is_relative_to(ARTIFACTS):
        raise ValueError("Inventory must be under artifacts")
    inventory = json.loads(inventory_path.read_text(encoding="utf-8"))
    sample = Path(inventory["summary"]["source"]).resolve(strict=True)
    photos = [f for f in inventory["files"] if f["extension"] in {"jpg", "jpeg"} and "metadata" in f]
    original = next(f for f in photos if value(f["metadata"], "Orientation") == 1 and int(value(f["metadata"], "ImageWidth") or 0) >= 2000 and "(1)" not in f["path"])
    other = next(f for f in photos if f["sha256"] != original["sha256"] and int(value(f["metadata"], "ImageWidth") or 0) >= 1600)
    video = min((f for f in inventory["files"] if "probe" in f and 2 <= float(f["probe"].get("format", {}).get("duration", 0)) <= 15), key=lambda f: f["bytes"])
    # Real distinct nearby captures, not three renamed copies of one photo.
    nearby = defaultdict(list)
    for f in photos:
        if f["sha256"] in {original["sha256"], other["sha256"]} or "(1)" in f["path"]:
            continue
        raw = value(f["metadata"], "DateTimeOriginal")
        try:
            date = datetime.strptime(str(raw)[:19], "%Y:%m:%d %H:%M:%S")
        except ValueError:
            continue
        nearby[(str(value(f["metadata"], "Model")), date.date())].append((date, f))
    sequence = None
    for items in nearby.values():
        items.sort(key=lambda pair: pair[0])
        for index in range(len(items) - 2):
            a, b, c = items[index:index + 3]
            if a[0] < b[0] < c[0] and (c[0] - a[0]).total_seconds() <= 5 and len({a[1]["sha256"], b[1]["sha256"], c[1]["sha256"]}) == 3:
                sequence = [a[1], b[1], c[1]]
                break
        if sequence:
            break
    if not sequence:
        raise ValueError("Three distinct nearby captures required for sequence case")
    seeds = [original, other, video, *sequence]
    for seed in seeds:
        path = Path(seed["path"]).resolve(strict=True)
        if not path.is_relative_to(sample) or sha(path) != seed["sha256"]:
            raise ValueError("Seed changed or is outside the authorized sample")
    base = (ARTIFACTS / "media-test-cases").resolve()
    if base.is_relative_to(sample) or sample.is_relative_to(base):
        raise ValueError("Fixtures and original sample must not overlap")
    root = base / (datetime.now(timezone.utc).strftime("%Y%m%dT%H%M%SZ") + "-" + uuid.uuid4().hex[:8])
    root.mkdir(parents=True, exist_ok=False)
    records = []

    def destination(relative):
        path = root / relative
        if not path.resolve().is_relative_to(root):
            raise ValueError("Fixture destination escaped owned directory")
        if path.exists():
            raise ValueError("Refusing to overwrite an existing fixture")
        path.parent.mkdir(parents=True, exist_ok=True)
        return path

    def record(relative, content, kind="media", capture=None):
        path = root / relative
        records.append({"path": relative, "contentId": content, "kind": kind,
            "captureId": capture, "sha256": sha(path), "bytes": path.stat().st_size})
        return path

    def copy(seed, relative, content, capture=None):
        source = Path(seed["path"]) if isinstance(seed, dict) else Path(seed)
        path = destination(relative)
        shutil.copy2(source, path)
        return record(relative, content, capture=capture)

    def transform(seed, relative, content, filters=None, video_mode=False):
        path = destination(relative)
        args = ["-v", "error", "-n", "-threads", "1", "-filter_threads", "1", "-i", str(seed)]
        if video_mode:
            args += ["-map", "0:v:0", "-map", "0:a?", "-vf", "scale=320:-2", "-c:v", "libx264", "-preset", "ultrafast", "-crf", "32", "-threads", "1", "-c:a", "aac", "-movflags", "+faststart"]
        else:
            args += ["-frames:v", "1", "-map_metadata", "-1", "-q:v", "8"]
            if filters:
                args += ["-vf", filters]
        code, _, error = run_tool(REPO / "src-tauri/tools/ffmpeg.exe", [*args, str(path)], 180)
        if code:
            raise RuntimeError(error)
        return record(relative, content, capture="video-capture" if video_mode else "photo-capture")

    a = copy(original, "sources/source-a/DCIM/IMG_0001.jpg", "photo-original", "photo-capture")
    copy(a, "sources/source-a/DCIM/IMG_0001_copia.jpg", "photo-original", "photo-capture")
    other_copy = copy(other, "sources/source-a/DCIM/IMG_0002.jpg", "photo-other", "other-capture")
    v = copy(video, "sources/source-a/DCIM/VID_0001.mp4", "video-original", "video-capture")
    copy(a, "sources/source-b/Pastas diferentes/renomeada.jpeg", "photo-original", "photo-capture")
    copy(v, "sources/source-b/Videos/ferias-renomeado.mp4", "video-original", "video-capture")
    copy(other_copy, "sources/source-b/Camera/IMG_0001.jpg", "photo-other", "other-capture")
    small = transform(a, "sources/source-b/Exportadas/IMG_0001_1280.jpg", "photo-small", "scale=1280:-2")
    transform(a, "sources/source-b/Exportadas/IMG_0001_recomprimida.jpg", "photo-recompressed")
    edited = transform(a, "sources/source-b/Editadas/IMG_0001_recorte_cor.jpg", "photo-edited", "crop=iw*0.8:ih*0.8,eq=saturation=0.5:contrast=1.1")

    def metadata_variant(relative, content, arguments):
        path = destination(relative)
        shutil.copy2(a, path)
        code, _, error = run_tool(REPO / "src-tauri/tools/exiftool.exe", ["-overwrite_original", *arguments, str(path)], 40)
        if code:
            raise RuntimeError(error)
        return record(relative, content, capture="photo-capture")

    metadata_variant("sources/source-b/Metadados/IMG_0001_metadados.jpg", "photo-metadata", ["-UserComment=Lumina: metadata-only fixture"])
    metadata_variant("sources/source-c/Conflitos/IMG_0001_data_divergente.jpg", "photo-date-conflict", ["-DateTimeOriginal=2030:01:02 03:04:05", "-UserComment=Lumina: intentional date conflict"])
    for relative, payload in [("sources/source-b/Problemas/invalida.jpg", b"LUMINA INVALID JPEG FIXTURE\n"), ("sources/source-b/Problemas/vazia.jpg", b"")]:
        destination(relative).write_bytes(payload)
        record(relative, relative.rsplit("/", 1)[1], kind="invalid")
    destination("sources/source-b/Notas/leia.txt").write_text("Non-media fixture; inventory should report excluded.\n", encoding="utf-8")
    record("sources/source-b/Notas/leia.txt", "non-media", kind="excluded")
    copy(a, "sources/source-c/Backup/foto_duplicada.jpg", "photo-original", "photo-capture")
    copy(a, "sources/source-c/WhatsApp/IMG-20200101-WA0001.jpg", "photo-original", "photo-capture")
    copy(small, "sources/source-c/Backup/reducao-renomeada.jpeg", "photo-small", "photo-capture")
    copy(edited, "sources/source-c/Publicadas/edicao-compartilhada.jpg", "photo-edited", "photo-capture")
    recompressed_video = transform(v, "sources/source-c/Videos/video-recomprimido.mp4", "video-recompressed", video_mode=True)
    copy(recompressed_video, "sources/source-c/Backup/video-recomprimido-copia.mp4", "video-recompressed", "video-capture")
    for index, seed in enumerate(sequence, 1):
        copy(seed, f"sources/source-c/Sequencia/SEQ_{index:04d}.jpg", f"sequence-{index}", f"sequence-capture-{index}")
    # Sessions are outside sources: their files must not inflate the main scan.
    copy(a, "sessions/card-v1/DCIM/IMG_0001.jpg", "photo-original", "photo-capture")
    copy(other_copy, "sessions/card-v2/DCIM/IMG_0001.jpg", "photo-other", "other-capture")
    copy(a, "sessions/card-v2/DCIM/conhecida-renomeada.jpg", "photo-original", "photo-capture")
    copy(a, "sessions/new-source/foto-reapareceu.jpg", "photo-original", "photo-capture")
    main = [r for r in records if r["path"].startswith("sources/")]
    media = [r for r in main if r["kind"] == "media"]
    classes = defaultdict(list)
    for r in media:
        classes[r["contentId"]].append(r["path"])
    # Assert construction only; test runner independently checks with native code.
    content_hashes = defaultdict(set)
    for r in media:
        content_hashes[r["contentId"]].add(r["sha256"])
    if any(len(hashes) != 1 for hashes in content_hashes.values()) or len({next(iter(h)) for h in content_hashes.values()}) != len(classes):
        raise AssertionError("Constructed binary classes do not match declared scenario")
    expected = {"mediaFiles": len(media), "uniqueValidContents": len(classes),
        "exactDuplicateOccurrences": len(media) - len(classes),
        "exactGroups": [paths for paths in classes.values() if len(paths) > 1],
        "invalidFiles": sum(r["kind"] == "invalid" for r in main),
        "excludedFiles": sum(r["kind"] == "excluded" for r in main)}
    manifest = {"schema": "lumina-generated-media-v1", "root": str(root),
        "sourceRoot": "sources", "createdAtUtc": datetime.now(timezone.utc).isoformat(),
        "seedInventory": str(inventory_path), "files": records, "expected": expected,
        "seeds": [{"path": seed["path"], "sha256": seed["sha256"]} for seed in seeds],
        "contracts": [
            "Exact copies stay one binary content across names, extensions and logical sources",
            "Same filename with different bytes stays separate",
            "Resized/recompressed/cropped/metadata-only variants are distinct binary contents",
            "Metadata-only edit preserves decoded pixels and must not be called byte-identical",
            "Date conflict requires review; neither newer date nor larger size chooses a winner",
            "Nearby real captures have distinct capture IDs; never discard a sequence member by similarity alone",
            "A reconnected simulated card can contain new bytes at the old path",
            "These are logical folders on one physical device, not independent backups"],
        "semanticExpectations": {
            "captureVersions": {"photo-capture": ["photo-original", "photo-small", "photo-recompressed", "photo-edited", "photo-metadata", "photo-date-conflict"], "video-capture": ["video-original", "video-recompressed"]},
            "preserveAllSequenceCaptures": ["sequence-capture-1", "sequence-capture-2", "sequence-capture-3"],
            "automaticVisualWinner": None,
            "status": "construction truth; production semantic grouping still requires implementation and validation"}}
    save(root / "manifest.json", manifest)
    for seed in seeds:
        if sha(seed["path"]) != seed["sha256"]:
            raise AssertionError("Original seed changed during construction")
    save(base / "latest.json", {"manifest": str(root / "manifest.json")})
    print(json.dumps({"manifest": str(root / "manifest.json"), "expected": expected, "originalSeedsUnchanged": True}, ensure_ascii=True), flush=True)
    return root / "manifest.json"


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--inventory", type=Path, default=ARTIFACTS / "amostra-teste-org/diagnostico-2026-11-21/inventory.json")
    build(parser.parse_args().inventory)
