use super::*;
use crate::process::{self, ProcessSpec};
fn ffmpeg(args: Vec<String>) {
    process::run(
        ProcessSpec::new("FFmpeg", "ffmpeg").args(args),
        &CancellationToken::default(),
    )
    .unwrap();
}
#[test]
fn generated_videos_compare_multiple_moments_audio_duration_and_resume_without_editing_sources() {
    let f = Fixture::new();
    let (source, path) = f.source("videos", &[]);
    let original = path.join("original.mp4");
    ffmpeg(
        [
            "-v",
            "error",
            "-nostdin",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=size=128x96:rate=12:duration=4",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=400:duration=4:sample_rate=8000",
            "-c:v",
            "libx264",
            "-threads",
            "1",
            "-preset",
            "ultrafast",
            "-crf",
            "18",
            "-c:a",
            "aac",
            "-shortest",
        ]
        .into_iter()
        .map(str::to_string)
        .chain([original.to_string_lossy().into_owned()])
        .collect(),
    );
    for (name, filter, duration) in [
        ("recompression.mp4", "anull", "4"),
        ("audio.mp4", "volume=0.1", "4"),
        ("short.mp4", "anull", "2"),
    ] {
        ffmpeg(
            ["-v", "error", "-nostdin", "-i"]
                .into_iter()
                .map(str::to_string)
                .chain([original.to_string_lossy().into_owned()])
                .chain(
                    [
                        "-t",
                        duration,
                        "-c:v",
                        "libx264",
                        "-threads",
                        "1",
                        "-preset",
                        "ultrafast",
                        "-crf",
                        "24",
                        "-af",
                        filter,
                        "-c:a",
                        "aac",
                    ]
                    .into_iter()
                    .map(str::to_string),
                )
                .chain([path.join(name).to_string_lossy().into_owned()])
                .collect(),
        );
    }
    let before = fs::read_dir(&path)
        .unwrap()
        .map(|e| {
            let p = e.unwrap().path();
            let h = storage::sha256(&p).unwrap();
            (p, h)
        })
        .collect::<Vec<_>>();
    f.scan(&source);
    let job = f
        .workspace
        .start_video_analysis(None, Some(&source))
        .unwrap();
    f.workspace.pause(&job).unwrap();
    f.workspace.execute_video_analysis(&job);
    assert_eq!(f.workspace.video_jobs().unwrap()[0].state, "paused");
    assert_eq!(f.scalar("SELECT COUNT(*) FROM video_profiles"), 0);
    f.workspace.resume_video_analysis(&job).unwrap();
    f.workspace.execute_video_analysis(&job);
    let jobs = f.workspace.video_jobs().unwrap();
    assert_eq!(jobs[0].state, "completed", "{:?}", jobs[0].last_error);
    assert_eq!(jobs[0].samples, 32);
    let contents = f.workspace.contents(Some(&source), 0, false).unwrap().items;
    let find = |name: &str| contents.iter().find(|c| c.filename == name).unwrap().id;
    let original_id = find("original.mp4");
    for (name, expected) in [
        ("recompression.mp4", "possible_recompression"),
        ("audio.mp4", "audio_change"),
        ("short.mp4", "duration_change"),
    ] {
        let report = f
            .workspace
            .video_report(original_id, find(name))
            .unwrap()
            .unwrap();
        assert_eq!(report.classification, expected, "{name}");
        assert!(report.sampled);
    }
    let review = f.workspace.review(original_id, 0, None).unwrap();
    assert!(review
        .related
        .items
        .iter()
        .any(|r| r.content.id == find("recompression.mp4")));
    assert_eq!(f.scalar("SELECT COUNT(*) FROM review_relations"), 0);
    assert_eq!(f.scalar("SELECT COUNT(*) FROM preservation"), 0);
    let conn = f.workspace.open().unwrap();
    let original_json: String = conn
        .query_row(
            "SELECT samples_json FROM video_profiles WHERE content_id=?1",
            [original_id],
            |r| r.get(0),
        )
        .unwrap();
    let samples: serde_json::Value = serde_json::from_str(&original_json).unwrap();
    conn.execute("UPDATE video_profiles SET samples_json=json_remove(samples_json,'$[7]','$[6]','$[5]','$[4]'),complete=0 WHERE content_id=?1",[original_id]).unwrap();
    assert!(f
        .workspace
        .video_report(original_id, find("recompression.mp4"))
        .unwrap()
        .is_none());
    let cached = f
        .workspace
        .start_video_analysis(Some((original_id, find("recompression.mp4"))), None)
        .unwrap();
    f.workspace.execute_video_analysis(&cached);
    assert_eq!(f.workspace.video_jobs().unwrap()[0].state, "completed");
    let resumed_json: String = conn
        .query_row(
            "SELECT samples_json FROM video_profiles WHERE content_id=?1",
            [original_id],
            |r| r.get(0),
        )
        .unwrap();
    let resumed: serde_json::Value = serde_json::from_str(&resumed_json).unwrap();
    assert_eq!(
        &samples.as_array().unwrap()[..4],
        &resumed.as_array().unwrap()[..4]
    );
    for (p, h) in before {
        assert_eq!(storage::sha256(&p).unwrap(), h);
    }
}
#[test]
fn video_jobs_reject_photos_and_reopening_preserves_interrupted_work() {
    let f = Fixture::new();
    let a = review_content(&f, "one");
    let b = review_content(&f, "two");
    assert!(f
        .workspace
        .start_video_analysis(Some((a, b)), None)
        .is_err());
    let conn = f.workspace.open().unwrap();
    conn.execute(
        "UPDATE content_media SET family='video' WHERE content_id IN(?1,?2)",
        params![a, b],
    )
    .unwrap();
    // Byte fixtures need a media row; review_content does not guarantee one.
    conn.execute("INSERT OR IGNORE INTO content_media(content_id,version,family,state,preview_state,report_json,inspected_at) SELECT id,1,'video','structure_read','unavailable','{}',?1 FROM contents WHERE id IN(?2,?3)",params![now(),a,b]).unwrap();
    let id = f
        .workspace
        .start_video_analysis(Some((a, b)), None)
        .unwrap();
    let profile = f.root.join("profile");
    drop(conn);
    drop(f.workspace);
    let reopened = Workspace::new(&profile);
    assert_eq!(reopened.video_jobs().unwrap()[0].state, "interrupted");
    reopened.resume_video_analysis(&id).unwrap();
    reopened.execute_video_analysis(&id);
    assert_eq!(reopened.video_jobs().unwrap()[0].state, "incomplete");
}
