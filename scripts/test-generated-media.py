"""Verify constructed fixture contracts and optionally exercise the native Rust engine."""
from __future__ import annotations

import argparse
from collections import defaultdict
import importlib.util
import json
import os
from pathlib import Path
import re
import subprocess
import sys

sys.dont_write_bytecode = True
spec = importlib.util.spec_from_file_location("fixture_builder", Path(__file__).with_name("create-media-test-cases.py"))
builder = importlib.util.module_from_spec(spec)
spec.loader.exec_module(builder)
REPO, ARTIFACTS, run_tool, save, sha = builder.REPO, builder.ARTIFACTS, builder.run_tool, builder.save, builder.sha


def test(manifest_path, native=False):
    manifest_path = manifest_path.resolve(strict=True)
    base = (ARTIFACTS / "media-test-cases").resolve(strict=True)
    if not manifest_path.is_relative_to(base):
        raise ValueError("Manifest must be beneath artifacts/media-test-cases")
    root = manifest_path.parent
    m = json.loads(manifest_path.read_text(encoding="utf-8"))
    if m["schema"] != "lumina-generated-media-v1":
        raise ValueError("Unknown fixture schema")
    checks, cache = [], {}
    report = {"fixtureChecks": checks, "nativeRequested": native, "nativePassed": None,
        "semanticContracts": {"status": "pending production implementation", "notProvenByFixtureChecks": ["global source comparison before centralization", "automatic edit/version grouping", "automatic best-version decisions", "burst recognition", "human decision reuse and undo", "Google Drive verification"]}}

    def check(name, condition, **details):
        checks.append({"name": name, "passed": bool(condition), **details})
        print(json.dumps(checks[-1], ensure_ascii=True), flush=True)
        if not condition:
            save(root / "test-results.json", report)
            raise AssertionError(name)

    def path(record):
        p = (root / record["path"]).resolve(strict=True)
        if not p.is_relative_to(root):
            raise ValueError("Fixture path escaped root")
        return p

    def content(name):
        return next(r for r in m["files"] if r["contentId"] == name and r["path"].startswith("sources/"))

    def probe(record):
        key = record["path"]
        if key not in cache:
            code, text, error = run_tool(REPO / "src-tauri/tools/ffprobe.exe", ["-v", "error", "-show_format", "-show_streams", "-of", "json", str(path(record))], 40)
            if code:
                raise RuntimeError(error)
            cache[key] = json.loads(text)
        return cache[key]

    def stream(record):
        return next(s for s in probe(record)["streams"] if s["codec_type"] == "video")

    def rgb(record):
        code, text, error = run_tool(REPO / "src-tauri/tools/ffmpeg.exe", ["-v", "error", "-noautorotate", "-i", str(path(record)), "-map", "0:v:0", "-frames:v", "1", "-threads", "1", "-pix_fmt", "rgb24", "-f", "hash", "-hash", "sha256", "-"], 40)
        match = re.fullmatch(r"SHA256=([0-9a-f]{64})\s*", text)
        if code or not match:
            raise RuntimeError(error or "Invalid RGB hash")
        return match.group(1)

    main = [r for r in m["files"] if r["path"].startswith("sources/")]
    actual_paths = {p.relative_to(root).as_posix() for p in (root / m["sourceRoot"]).rglob("*") if p.is_file()}
    check("source_tree_matches_manifest", actual_paths == {r["path"] for r in main}, files=len(main))
    check("fixture_bytes_match_recorded_hashes", all(sha(path(r)) == r["sha256"] for r in m["files"]), files=len(m["files"]))
    check("original_seed_files_unchanged", all(sha(seed["path"]) == seed["sha256"] for seed in m["seeds"]), seeds=len(m["seeds"]))
    media = [r for r in main if r["kind"] == "media"]
    declared, observed = defaultdict(set), defaultdict(set)
    for r in media:
        declared[r["contentId"]].add(r["path"])
        observed[sha(path(r))].add(r["path"])
    check("all_binary_equivalence_classes_match_declared_truth", {frozenset(g) for g in declared.values()} == {frozenset(g) for g in observed.values()}, validFiles=len(media), uniqueContents=len(observed))
    check("exact_groups_include_renames_and_cross_source_copies", {frozenset(g) for g in m["expected"]["exactGroups"]} == {frozenset(g) for g in observed.values() if len(g) > 1}, groups=len(m["expected"]["exactGroups"]))
    same_name_a = next(r for r in main if r["path"] == "sources/source-a/DCIM/IMG_0001.jpg")
    same_name_b = next(r for r in main if r["path"] == "sources/source-b/Camera/IMG_0001.jpg")
    check("same_filename_different_bytes_stays_separate", path(same_name_a).name == path(same_name_b).name and sha(path(same_name_a)) != sha(path(same_name_b)))
    orig, small, recompressed, edited, meta, conflict = [content(c) for c in ["photo-original", "photo-small", "photo-recompressed", "photo-edited", "photo-metadata", "photo-date-conflict"]]
    original_size = (stream(orig)["width"], stream(orig)["height"])
    check("reduced_version_has_fewer_pixels_and_distinct_bytes", stream(small)["width"] == 1280 and stream(small)["width"] * stream(small)["height"] < original_size[0] * original_size[1] and sha(path(small)) != sha(path(orig)))
    check("recompression_is_not_a_binary_duplicate", (stream(recompressed)["width"], stream(recompressed)["height"]) == original_size and sha(path(recompressed)) != sha(path(orig)))
    check("cropped_edit_is_distinct_and_smaller_in_dimensions", stream(edited)["width"] < original_size[0] and stream(edited)["height"] < original_size[1] and sha(path(edited)) != sha(path(orig)))
    original_pixels = rgb(orig)
    check("metadata_only_variant_preserves_decoded_pixels_but_not_bytes", original_pixels == rgb(meta) and sha(path(orig)) != sha(path(meta)))
    code, text, error = run_tool(REPO / "src-tauri/tools/exiftool.exe", ["-json", "-DateTimeOriginal", str(path(conflict))], 30)
    check("date_conflict_is_explicit", code == 0 and json.loads(text)[0].get("DateTimeOriginal") == "2030:01:02 03:04:05")
    sequence = [content(f"sequence-{i}") for i in range(1, 4)]
    check("sequence_contains_three_distinct_images_not_renamed_copies", len({rgb(r) for r in sequence}) == 3 and len({r["captureId"] for r in sequence}) == 3)
    vo, vr = content("video-original"), content("video-recompressed")
    durations = [float(probe(r)["format"]["duration"]) for r in [vo, vr]]
    check("video_recompression_keeps_complete_duration", abs(durations[0] - durations[1]) <= 0.15 and sha(path(vo)) != sha(path(vr)), durations=durations)
    for r in [r for r in main if r["kind"] == "invalid"]:
        # FFprobe may recognize a JPEG extension with zero dimensions and still
        # exit successfully. Require a real frame decode for this negative case.
        code, _, _ = run_tool(REPO / "src-tauri/tools/ffmpeg.exe", ["-v", "error", "-i", str(path(r)), "-frames:v", "1", "-f", "null", "-"], 30)
        check("invalid_media_rejected_" + path(r).name, code != 0)
    card1 = next(r for r in m["files"] if r["path"] == "sessions/card-v1/DCIM/IMG_0001.jpg")
    card2 = next(r for r in m["files"] if r["path"] == "sessions/card-v2/DCIM/IMG_0001.jpg")
    check("reused_card_same_relative_path_has_new_bytes", sha(path(card1)) != sha(path(card2)))
    if native:
        profile = root / "native-profile"
        profile.mkdir(exist_ok=True)
        env = {**os.environ, "LUMINA_FIXTURE_MANIFEST": str(manifest_path), "LUMINA_DATA_DIR": str(profile), "LC_ALL": "C", "LC_CTYPE": "C", "LANG": "C"}
        command = ["cargo", "test", "--manifest-path", str(REPO / "src-tauri/Cargo.toml"), "--lib", "generated_media_", "--", "--ignored", "--nocapture", "--test-threads=1"]
        print("Running native Rust engine tests with isolated catalog/profile...", flush=True)
        result = subprocess.run(command, cwd=REPO, env=env, capture_output=True, timeout=600, creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))
        log = result.stdout.decode("utf-8", errors="replace") + result.stderr.decode("utf-8", errors="replace")
        (root / "native-tests.log").write_text(log, encoding="utf-8")
        report["nativePassed"] = result.returncode == 0
        report["nativeExitCode"] = result.returncode
        print(log[-10000:], flush=True)
        if result.returncode:
            save(root / "test-results.json", report)
            raise AssertionError("Native tests failed; inspect native-tests.log")
    # Recheck originals and generated inputs after the native workflow ran.
    check("generated_inputs_and_originals_preserved_after_tests", all(sha(path(r)) == r["sha256"] for r in m["files"]) and all(sha(seed["path"]) == seed["sha256"] for seed in m["seeds"]))
    save(root / "test-results.json", report)
    print(json.dumps({"passedFixtureChecks": len(checks), "nativePassed": report["nativePassed"], "report": str(root / "test-results.json")}), flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--manifest", type=Path)
    parser.add_argument("--native", action="store_true")
    args = parser.parse_args()
    manifest = args.manifest or Path(json.loads((ARTIFACTS / "media-test-cases/latest.json").read_text(encoding="utf-8"))["manifest"])
    test(manifest, args.native)
