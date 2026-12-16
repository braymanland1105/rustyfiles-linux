//! Video conversion through the system's `ffmpeg` (and `ffprobe` for the length): the encoders a
//! Linux desktop already has, instead of bundling one. Everything ffmpeg does not have installed is
//! said in its own error.

use std::io::BufRead as _;
use std::path::Path;
use std::process::{Command, Stdio};

use rf_convert::{Encoders, VideoJob, VideoOptions, VideoQuality, VideoTarget};

/// What this machine's ffmpeg can encode.
pub fn encoders() -> Encoders {
    let Ok(out) = Command::new("ffmpeg").args(["-hide_banner", "-encoders"]).output() else { return Encoders::default() };
    let text = String::from_utf8_lossy(&out.stdout);
    let has = |names: &[&str]| text.split_whitespace().any(|w| names.contains(&w));
    Encoders {
        hevc: has(&["libx265", "hevc_nvenc", "hevc_vaapi", "hevc_amf", "hevc_qsv"]),
        av1: has(&["libsvtav1", "libaom-av1", "librav1e", "av1_nvenc", "av1_vaapi", "av1_amf", "av1_qsv"]),
        mp3: has(&["libmp3lame", "mp3"]),
    }
}

/// The encoders, looked for once.
pub fn encoders_cached() -> Encoders {
    static E: std::sync::OnceLock<Encoders> = std::sync::OnceLock::new();
    *E.get_or_init(encoders)
}

pub fn default_options() -> VideoOptions {
    VideoOptions::default()
}

/// What the work tells its caller.
pub trait Reporter {
    /// How far the work is (0 to 1). `false` asks the work to stop.
    fn progress(&mut self, done: f64) -> bool;
    /// Something that did not stop the work but the user should know.
    fn note(&mut self, _what: &str) {}
}

/// The stop of a conversion the caller asked for.
#[derive(Debug)]
pub struct Stopped;
impl std::fmt::Display for Stopped {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("stopped")
    }
}
impl std::error::Error for Stopped {}

/// The length of a video in milliseconds, when ffprobe says.
fn duration_ms(path: &Path) -> Option<f64> {
    let out = Command::new("ffprobe")
        .args(["-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0"])
        .arg(path)
        .output()
        .ok()?;
    let secs = String::from_utf8_lossy(&out.stdout).trim().parse::<f64>().ok()?;
    (secs > 0.0).then(|| secs * 1000.0)
}

/// The ffmpeg arguments for a job (without the progress and the destination).
fn ffmpeg_args(job: &VideoJob) -> Vec<String> {
    use VideoTarget::*;
    let mut a: Vec<String> = vec!["-hide_banner".into(), "-y".into(), "-i".into(), job.source.to_string_lossy().into_owned()];
    let crf = match job.options.quality {
        VideoQuality::Low => 30,
        VideoQuality::Medium => 23,
        VideoQuality::High => 18,
    }
    .to_string();
    // a smaller video when asked, keeping its shape (the short side is the limit)
    let mut filter: Option<String> = match job.options.short_side.filter(|l| *l >= 2) {
        Some(l) => Some(format!("scale='if(gte(iw,ih),-2,min(iw,{l}))':'if(gte(iw,ih),min(ih,{l}),-2)'")),
        None => None,
    };
    let mut push = |a: &mut Vec<String>, args: &[&str]| a.extend(args.iter().map(|s| s.to_string()));
    match job.target {
        Mp4H264 => push(&mut a, &["-c:v", "libx264", "-preset", "medium", "-crf", &crf, "-c:a", "aac", "-b:a", "192k", "-movflags", "+faststart"]),
        Mp4Hevc => push(&mut a, &["-c:v", "libx265", "-crf", &crf, "-c:a", "aac", "-b:a", "192k", "-movflags", "+faststart"]),
        Mp4Av1 => push(&mut a, &["-c:v", "libsvtav1", "-crf", &crf, "-c:a", "aac", "-b:a", "192k", "-movflags", "+faststart"]),
        M4a => push(&mut a, &["-vn", "-c:a", "aac", "-b:a", "192k"]),
        Mp3 => push(&mut a, &["-vn", "-c:a", "libmp3lame", "-q:a", "2"]),
        Wav => push(&mut a, &["-vn", "-c:a", "pcm_s16le"]),
        Gif => {
            let side = job.options.gif_side.max(16);
            let fps = job.options.fps.max(1);
            let chain = format!("fps={fps},scale={side}:-1:flags=lanczos,split[s0][s1];[s0]palettegen[p];[s1][p]paletteuse");
            filter = Some(match filter {
                Some(f) => format!("{f},{chain}"),
                None => chain,
            });
            push(&mut a, &["-loop", "0"]);
        }
        FramePng => {
            push(&mut a, &["-ss", &format!("{}", job.options.at_secs.max(0.0)), "-frames:v", "1", "-c:v", "png"]);
        }
        FrameJpeg => {
            push(&mut a, &["-ss", &format!("{}", job.options.at_secs.max(0.0)), "-frames:v", "1", "-c:v", "mjpeg", "-q:v", "2"]);
        }
    }
    if let Some(f) = filter {
        push(&mut a, &["-vf", &f]);
    }
    a
}

/// Converts one video with `ffmpeg`, progress through `ffmpeg -progress`, a cancel by killing it.
pub fn run(job: &VideoJob, rep: &mut dyn Reporter) -> anyhow::Result<()> {
    anyhow::ensure!(job.source != job.dest, "a video cannot be converted onto itself");
    anyhow::ensure!(crate::on_path("ffmpeg"), "ffmpeg is needed for video conversion (pacman -S ffmpeg)");
    let total = duration_ms(&job.source);
    let mut args = ffmpeg_args(job);
    args.extend(["-progress".into(), "pipe:1".into(), "-nostats".into(), job.dest.to_string_lossy().into_owned()]);
    let mut child = Command::new("ffmpeg").args(&args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()?;
    let mut stopped = false;
    if let Some(out) = child.stdout.take() {
        for line in std::io::BufReader::new(out).lines().map_while(Result::ok) {
            let Some(v) = line.strip_prefix("out_time_us=") else { continue };
            let done_ms = v.trim().parse::<f64>().unwrap_or(0.0) / 1000.0;
            let fraction = total.filter(|t| *t > 0.0).map(|t| (done_ms / t).clamp(0.0, 1.0)).unwrap_or(0.0);
            if !rep.progress(fraction) {
                stopped = true;
                let _ = child.kill();
                break;
            }
        }
    }
    let status = child.wait()?;
    if stopped {
        let _ = std::fs::remove_file(&job.dest);
        return Err(Stopped.into());
    }
    anyhow::ensure!(status.success(), "ffmpeg could not convert {}", job.source.display());
    if job.target == VideoTarget::Gif {
        rep.note("a GIF has no sound");
    }
    rep.progress(1.0);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    struct Seen {
        progress: Vec<f64>,
        notes: Vec<String>,
    }
    impl Reporter for Seen {
        fn progress(&mut self, done: f64) -> bool {
            self.progress.push(done);
            true
        }
        fn note(&mut self, what: &str) {
            self.notes.push(what.to_string());
        }
    }

    /// A half-second test video, made by ffmpeg.
    fn test_video(dir: &Path) -> PathBuf {
        let path = dir.join("test.mp4");
        let ok = Command::new("ffmpeg")
            .args(["-hide_banner", "-y", "-f", "lavfi", "-i", "testsrc=duration=0.5:size=160x120:rate=10", "-c:v", "libx264", "-pix_fmt", "yuv420p"])
            .arg(&path)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success());
        assert!(ok, "the test video was made");
        path
    }

    #[test]
    fn a_video_becomes_a_gif_and_a_frame_and_progress_is_reported() {
        if !crate::on_path("ffmpeg") {
            return;
        }
        let d = std::env::temp_dir().join(format!("rf-linux-video-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let source = test_video(&d);

        let gif = d.join("out.gif");
        let mut seen = Seen { progress: Vec::new(), notes: Vec::new() };
        let job = VideoJob { source: source.clone(), dest: gif.clone(), target: VideoTarget::Gif, options: VideoOptions::default() };
        run(&job, &mut seen).unwrap();
        assert!(std::fs::metadata(&gif).unwrap().len() > 100);
        assert_eq!(seen.notes, ["a GIF has no sound"]);
        assert!(seen.progress.last().is_some_and(|p| *p >= 1.0));

        let png = d.join("frame.png");
        let job = VideoJob { source, dest: png.clone(), target: VideoTarget::FramePng, options: VideoOptions::default() };
        run(&job, &mut Seen { progress: Vec::new(), notes: Vec::new() }).unwrap();
        let img = image::open(&png).unwrap();
        assert_eq!((img.width(), img.height()), (160, 120));

        // a cancel stops it and leaves no half file
        let wav = d.join("out.wav");
        let job = VideoJob { source: d.join("test.mp4"), dest: wav.clone(), target: VideoTarget::Wav, options: VideoOptions::default() };
        struct No;
        impl Reporter for No {
            fn progress(&mut self, _: f64) -> bool {
                false
            }
        }
        assert!(run(&job, &mut No).is_err());
        assert!(!wav.exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_arguments_name_the_encoder_of_each_target() {
        let job = |target| VideoJob { source: "/in/a.mp4".into(), dest: "/out/b".into(), target, options: VideoOptions::default() };
        let has = |target, want: &str| ffmpeg_args(&job(target)).iter().any(|a| a == want);
        assert!(has(VideoTarget::Mp4H264, "libx264"));
        assert!(has(VideoTarget::Mp4Hevc, "libx265"));
        assert!(has(VideoTarget::Mp4Av1, "libsvtav1"));
        assert!(has(VideoTarget::Mp3, "libmp3lame"));
        assert!(has(VideoTarget::Wav, "pcm_s16le"));
        assert!(has(VideoTarget::Gif, "-loop"));
        assert!(has(VideoTarget::FrameJpeg, "mjpeg"));
    }
}
