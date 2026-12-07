"""Read-only diagnostic inventory, not a replacement for Lumina's application engine.

Uses SHA-256 plus the repository's ExifTool and FFprobe binaries. Writes reports
only beneath the ignored artifacts directory, never into the selected source.
It does not identify visual duplicates, choose winners or authorize deletion.
"""
from __future__ import annotations

import argparse
from collections import Counter, defaultdict
from datetime import datetime, timezone
import hashlib
import json
import os
from pathlib import Path
import re
import stat
import subprocess
import time

REPO = Path(__file__).resolve().parent.parent
ARTIFACTS = (REPO / "artifacts").resolve()
TAGS = [
    "FileType", "MIMEType", "ImageWidth", "ImageHeight", "ExifImageWidth",
    "ExifImageHeight", "Orientation", "Make", "Model", "Software",
    "ProcessingSoftware", "DateTimeOriginal", "CreateDate", "ModifyDate",
    "OffsetTimeOriginal", "OffsetTime", "SubSecTimeOriginal", "MediaCreateDate",
    "TrackCreateDate", "Duration", "VideoFrameRate", "CompressorID",
    "GPSLatitude", "GPSLongitude", "GPSAltitude", "GPSDateTime",
    "BurstUUID", "BurstID", "BurstNumber", "SequenceNumber", "ContentIdentifier",
    "Warning", "Error",
]


def save(path: Path, value):
    temporary = path.with_suffix(path.suffix + ".part")
    temporary.write_text(json.dumps(value, ensure_ascii=False, indent=2), encoding="utf-8")
    temporary.replace(path)


def run_tool(program: Path, arguments: list[str], timeout: int):
    environment = {**os.environ, "LC_ALL": "C", "LC_CTYPE": "C", "LANG": "C"}
    result = subprocess.run(
        [str(program), *arguments], capture_output=True, timeout=timeout,
        creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0), env=environment,
    )
    return result.returncode, result.stdout.decode("utf-8", errors="replace"), result.stderr.decode("utf-8", errors="replace")


def value(metadata, tag):
    for key, item in metadata.items():
        if key.split(":")[-1] == tag:
            return item
    return None


def normalized(path):
    return os.path.normcase(str(Path(path).resolve()))


def inspect(root: Path, output: Path):
    started = time.monotonic()
    root = root.resolve(strict=True)
    output = output.resolve()
    if not root.is_dir():
        raise ValueError("Source must be a directory")
    if not output.is_relative_to(ARTIFACTS) or output == ARTIFACTS:
        raise ValueError("Report directory must be a named directory beneath repository artifacts")
    if output.is_relative_to(root) or root.is_relative_to(output):
        raise ValueError("Source and report directories must not overlap")
    output.mkdir(parents=True, exist_ok=True)
    # Same extension policy as the application; no separate supported-format list.
    formats = (REPO / "src-tauri/src/formats.rs").read_text(encoding="utf-8")
    policy = re.search(r"pub const SUPPORTED_EXTENSIONS:.*?= &\[(.*?)\];", formats, re.S)
    video_policy = re.search(r"pub const VIDEO_EXTENSIONS:.*?= &\[(.*?)\];", formats, re.S)
    if not policy or not video_policy:
        raise ValueError("Application format policy not found")
    supported = set(re.findall(r'"([^\"]+)"', policy.group(1)))
    videos = set(re.findall(r'"([^\"]+)"', video_policy.group(1)))
    files, errors, skipped, tool_messages = [], [], [], []

    def walk(directory):
        try:
            with os.scandir(directory) as entries:
                for entry in sorted(entries, key=lambda item: item.name.casefold()):
                    try:
                        info = entry.stat(follow_symlinks=False)
                        if entry.is_symlink() or getattr(info, "st_file_attributes", 0) & getattr(stat, "FILE_ATTRIBUTE_REPARSE_POINT", 1024):
                            skipped.append({"path": str(Path(entry.path).relative_to(root)), "reason": "link_or_reparse_point"})
                        elif entry.is_dir(follow_symlinks=False):
                            walk(entry.path)
                        elif entry.is_file(follow_symlinks=False):
                            path = Path(entry.path)
                            if not path.resolve().is_relative_to(root):
                                raise ValueError("Resolved file outside selected source")
                            relative = path.relative_to(root).as_posix()
                            files.append({"path": str(path), "relativePath": relative,
                                "extension": path.suffix.lstrip(".").lower(), "bytes": info.st_size,
                                "mtimeNs": info.st_mtime_ns, "fileIdentity": f"{info.st_dev}:{info.st_ino}",
                                "folderYear": relative.split("/")[0], "state": "observed"})
                    except (OSError, ValueError) as error:
                        errors.append({"stage": "enumeration", "path": entry.path, "error": str(error)})
        except OSError as error:
            errors.append({"stage": "enumeration", "path": str(directory), "error": str(error)})

    walk(root)
    total_bytes = sum(item["bytes"] for item in files)
    print(json.dumps({"stage": "enumeration", "files": len(files), "bytes": total_bytes, "errors": len(errors)}, ensure_ascii=True), flush=True)
    hashes = defaultdict(list)
    for index, item in enumerate(files, 1):
        if item["extension"] not in supported:
            item["state"] = "outside_format_policy"
            continue
        try:
            path = Path(item["path"])
            before = path.stat()
            if (before.st_size, before.st_mtime_ns) != (item["bytes"], item["mtimeNs"]):
                raise ValueError("File changed after enumeration")
            digest = hashlib.sha256()
            with path.open("rb") as stream:
                while chunk := stream.read(8 * 1024 * 1024):
                    digest.update(chunk)
            after = path.stat()
            if (after.st_size, after.st_mtime_ns, after.st_ino) != (before.st_size, before.st_mtime_ns, before.st_ino):
                raise ValueError("File changed while hashing")
            item.update(sha256=digest.hexdigest(), state="hashed")
            hashes[item["sha256"]].append(item)
        except (OSError, ValueError) as error:
            item.update(state="read_error", error=str(error))
            errors.append({"stage": "hash", "path": item["path"], "error": str(error)})
        if index % 100 == 0 or index == len(files):
            print(json.dumps({"stage": "hash", "processed": index, "total": len(files)}), flush=True)
    hash_seconds = round(time.monotonic() - started, 3)
    by_path = {normalized(item["path"]): item for item in files}
    exiftool = REPO / "src-tauri/tools/exiftool.exe"
    ffprobe = REPO / "src-tauri/tools/ffprobe.exe"
    _, exif_version, _ = run_tool(exiftool, ["-ver"], 20)
    _, probe_version, _ = run_tool(ffprobe, ["-version"], 20)
    candidates = [item for item in files if item["state"] == "hashed"]
    for offset in range(0, len(candidates), 100):
        batch = candidates[offset:offset + 100]
        try:
            code, text, diagnostic = run_tool(exiftool, ["-json", "-G1", "-n", "-charset", "filename=UTF8", *["-" + tag for tag in TAGS], *[item["path"] for item in batch]], 180)
            data = json.loads(text)
            for metadata in data:
                item = by_path.get(normalized(metadata.get("SourceFile", "")))
                if item:
                    item["metadata"] = metadata
            if diagnostic.strip():
                tool_messages.append({"stage": "metadata_tool", "batch": offset // 100 + 1, "exitCode": code, "diagnostic": diagnostic[:4000]})
            if code:
                errors.append({"stage": "metadata_tool", "batch": offset // 100 + 1, "exitCode": code, "diagnostic": diagnostic[:4000]})
        except (subprocess.TimeoutExpired, OSError, ValueError) as error:
            errors.append({"stage": "metadata_batch", "batch": offset // 100 + 1, "error": str(error)})
        print(json.dumps({"stage": "metadata", "processed": min(offset + 100, len(candidates)), "total": len(candidates)}), flush=True)
    video_files = [item for item in candidates if item["extension"] in videos]
    for index, item in enumerate(video_files, 1):
        try:
            code, text, diagnostic = run_tool(ffprobe, ["-v", "error", "-show_format", "-show_streams", "-of", "json", item["path"]], 40)
            if code:
                raise ValueError(diagnostic[:4000] or f"FFprobe exit {code}")
            item["probe"] = json.loads(text)
        except (subprocess.TimeoutExpired, OSError, ValueError) as error:
            errors.append({"stage": "video_probe", "path": item["path"], "error": str(error)})
        if index % 10 == 0 or index == len(video_files):
            print(json.dumps({"stage": "video_probe", "processed": index, "total": len(video_files)}), flush=True)
    exact = []
    for digest, members in hashes.items():
        if len(members) > 1:
            exact.append({"sha256": digest, "bytesPerFile": members[0]["bytes"],
                "occurrences": len(members), "distinctFileIdentities": len({m["fileIdentity"] for m in members}),
                "paths": [m["relativePath"] for m in members]})
    exact.sort(key=lambda group: (-group["occurrences"], -group["bytesPerFile"]))
    capture_times, devices, software = defaultdict(list), Counter(), Counter()
    hints = {"whatsappFilename": [], "burstFilename": [], "editorMetadata": [], "folderYearDiffersFromCapture": []}
    has_gps, no_camera_date, metadata_missing = 0, 0, 0
    for item in candidates:
        name = Path(item["path"]).name
        if re.search(r"-WA\d+", name, re.I):
            hints["whatsappFilename"].append(item["relativePath"])
        if re.search(r"BURST", name, re.I):
            hints["burstFilename"].append(item["relativePath"])
        metadata = item.get("metadata", {})
        if not metadata:
            metadata_missing += 1
        model = value(metadata, "Model")
        if model:
            devices[str(model)] += 1
        programs = sorted({str(v) for k, v in metadata.items() if k.split(":")[-1] in {"Software", "ProcessingSoftware"}})
        for program in programs:
            software[program] += 1
        if any(re.search(r"photoshop|lightroom", program, re.I) for program in programs):
            hints["editorMetadata"].append({"path": item["relativePath"], "software": programs})
        if value(metadata, "GPSLatitude") is not None and value(metadata, "GPSLongitude") is not None:
            has_gps += 1
        capture = value(metadata, "DateTimeOriginal")
        if capture:
            capture_times[str(capture)].append(item)
            year = str(capture)[:4]
            if year.isdigit() and item["folderYear"].isdigit() and year != item["folderYear"]:
                hints["folderYearDiffersFromCapture"].append({"path": item["relativePath"], "cameraDate": capture})
        else:
            no_camera_date += 1
    same_time = [{"dateTimeOriginal": date, "files": len(items), "distinctContents": len({i["sha256"] for i in items}), "paths": [i["relativePath"] for i in items]} for date, items in capture_times.items() if len({i["sha256"] for i in items}) > 1]
    # Recheck only observed attributes. This is not a second cryptographic verification.
    changed_after_read = []
    for item in files:
        try:
            info = Path(item["path"]).stat()
            if (info.st_size, info.st_mtime_ns) != (item["bytes"], item["mtimeNs"]):
                changed_after_read.append(item["relativePath"])
        except OSError as error:
            changed_after_read.append(item["relativePath"])
            errors.append({"stage": "final_stat", "path": item["path"], "error": str(error)})
    summary = {
        "source": str(root), "scope": "Only the selected directory; no links/reparse points followed",
        "observedAtUtc": datetime.now(timezone.utc).isoformat(),
        "files": len(files), "bytes": total_bytes,
        "formats": dict(Counter(item["extension"] for item in files)),
        "folderYears": dict(Counter(item["folderYear"] for item in files)),
        "hashedFiles": sum(len(items) for items in hashes.values()), "uniqueContents": len(hashes),
        "exactDuplicateGroups": len(exact), "duplicateOccurrencesBeyondFirst": sum(len(items) - 1 for items in hashes.values()),
        "metadataRecords": sum("metadata" in item for item in files), "metadataMissing": metadata_missing,
        "videos": len(video_files), "videoProbeRecords": sum("probe" in item for item in files),
        "gpsFiles": has_gps, "withoutDateTimeOriginal": no_camera_date,
        "devicesRaw": dict(devices), "softwareRaw": dict(software),
        "hints": {key: len(items) for key, items in hints.items()},
        "sameCameraTimeDifferentContentsGroups": len(same_time),
        "errors": len(errors), "skippedLinks": len(skipped), "attributesChangedAfterRead": len(changed_after_read),
        "secondsThroughHash": hash_seconds, "secondsTotal": round(time.monotonic() - started, 3),
        "tools": {"sha256": "Python hashlib SHA-256, full files, 8 MiB read buffers", "formatPolicy": "src-tauri/src/formats.rs", "exiftool": exif_version.strip(), "ffprobe": probe_version.splitlines()[0] if probe_version else "unknown"},
        "limitations": ["Diagnostic report, not application integration or a preservation plan", "Filename, software and timestamp hints do not prove the same capture, an edit or a burst", "No visual similarity analysis, winner selection, full media decode, copying, upload or deletion performed", "No physical space savings inferred from repeated paths or hashes", "Final stat checks do not establish that source bytes stayed unchanged after hashing"],
    }
    save(output / "inventory.json", {"summary": summary, "files": files, "exactGroups": exact, "hints": hints, "sameCameraTimeCandidates": same_time, "errors": errors, "toolMessages": tool_messages, "skipped": skipped, "attributesChangedAfterRead": changed_after_read})
    save(output / "summary.json", summary)
    print(json.dumps(summary, ensure_ascii=True), flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--source", required=True, type=Path)
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    inspect(args.source, args.output)
