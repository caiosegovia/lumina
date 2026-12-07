"""Compare first-frame decoded pixels only for timestamp candidates in a diagnostic.

Uses the bundled FFmpeg; never modifies source media. Pixel equality is separate
from binary identity, metadata compatibility, preservation and visual similarity.
"""
import argparse
from collections import defaultdict
import importlib.util
import json
from pathlib import Path
import re
import subprocess
import sys

sys.dont_write_bytecode = True
spec = importlib.util.spec_from_file_location("sample_diagnostic", Path(__file__).with_name("inspect-media-sample.py"))
diagnostic = importlib.util.module_from_spec(spec)
spec.loader.exec_module(diagnostic)
ARTIFACTS, REPO, run_tool, save, value = diagnostic.ARTIFACTS, diagnostic.REPO, diagnostic.run_tool, diagnostic.save, diagnostic.value


def inspect(inventory_path: Path):
    inventory_path = inventory_path.resolve(strict=True)
    if not inventory_path.is_relative_to(ARTIFACTS):
        raise ValueError("Diagnostic must be beneath repository artifacts")
    data = json.loads(inventory_path.read_text(encoding="utf-8"))
    root = Path(data["summary"]["source"]).resolve(strict=True)
    # ExifTool reports successful batch summaries on stderr; retain them as
    # tool messages instead of errors, without repeating source reads.
    errors, messages = [], data.get("toolMessages", [])
    for error in data["errors"]:
        if error.get("stage") == "metadata_tool" and error.get("exitCode") == 0 and re.fullmatch(r"\s*\d+ image files read\s*", error.get("diagnostic", "")):
            messages.append(error)
        else:
            errors.append(error)
    data["errors"], data["toolMessages"] = errors, messages
    data["summary"]["errors"] = len(errors)
    files = {f["relativePath"]: f for f in data["files"]}
    candidates = sorted({p for group in data["sameCameraTimeCandidates"] for p in group["paths"] if files[p]["extension"] in {"jpg", "jpeg", "png"}})
    rows, failures = [], []
    for index, relative in enumerate(candidates, 1):
        f = files[relative]
        try:
            path = Path(f["path"]).resolve(strict=True)
            if not path.is_relative_to(root):
                raise ValueError("Candidate outside selected source")
            info = path.stat()
            if (info.st_size, info.st_mtime_ns) != (f["bytes"], f["mtimeNs"]):
                raise ValueError("Source attributes changed after inventory")
            # The existing full-file hash remains the binary identity. Hashing
            # decoded RGB does not replace it and does not claim identical EXIF.
            code, text, diagnostic = run_tool(REPO / "src-tauri/tools/ffmpeg.exe", ["-v", "error", "-noautorotate", "-i", str(path), "-map", "0:v:0", "-frames:v", "1", "-threads", "1", "-pix_fmt", "rgb24", "-f", "hash", "-hash", "sha256", "-"], 40)
            match = re.fullmatch(r"SHA256=([0-9a-f]{64})\s*", text)
            if code or not match:
                raise ValueError(diagnostic[:2000] or f"FFmpeg exit {code}")
            metadata = f.get("metadata", {})
            row = {"path": relative, "binarySha256": f["sha256"], "rgbSha256": match.group(1),
                "width": metadata.get("File:ImageWidth", value(metadata, "ImageWidth")), "height": metadata.get("File:ImageHeight", value(metadata, "ImageHeight")),
                "orientation": value(metadata, "Orientation"),
                "software": value(metadata, "Software")}
            rows.append(row)
        except (OSError, ValueError, subprocess.TimeoutExpired) as error:
            failures.append({"path": relative, "error": str(error)})
        if index % 10 == 0 or index == len(candidates):
            print(json.dumps({"stage": "candidate_pixels", "processed": index, "total": len(candidates)}), flush=True)
    equal = defaultdict(list)
    for row in rows:
        # Unknown orientation is kept explicit; require an observed match for a
        # presentation-equivalence candidate, and do not conflate different sizes.
        if row["width"] and row["height"] and row["orientation"] is not None:
            equal[(row["rgbSha256"], row["width"], row["height"], row["orientation"])].append(row)
    groups = [items for items in equal.values() if len(items) > 1 and len({r["binarySha256"] for r in items}) > 1]
    result = {"scope": "Only still-image candidates sharing DateTimeOriginal; not an all-pairs visual scan",
        "method": "Bundled FFmpeg: first frame, no autorotation, rgb24 decoded pixel SHA-256; require same observed dimensions and EXIF orientation for grouping",
        "candidateFiles": len(candidates), "decodedFiles": len(rows), "pixelEqualDifferentBytesGroups": len(groups),
        "groups": groups, "files": rows, "errors": failures,
        "limitations": ["No winner is selected", "Same decoded pixels do not establish identical binary contents or metadata", "Different pixels do not prove a relevant edit or different capture", "Unknown/mismatched orientation is not grouped", "No source deletion or copy is authorized"]}
    save(inventory_path, data)
    save(inventory_path.parent / "summary.json", data["summary"])
    save(inventory_path.parent / "pixel-candidates.json", result)
    print(json.dumps({"candidateFiles": len(candidates), "decodedFiles": len(rows), "pixelEqualDifferentBytesGroups": len(groups), "errors": len(failures)}), flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("inventory", type=Path)
    inspect(parser.parse_args().inventory)
