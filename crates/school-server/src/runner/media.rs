//! Deterministic 2D media stages. Only repository templates can supply executable HTML.
use super::pages::Transcript;
use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use school_core::video::VideoScript;
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Output,
};
use tokio::process::Command;

async fn run(dir: &Path, bin: &str, args: &[&str], log: &mut Transcript) -> Result<Output> {
    let out = Command::new(bin)
        .current_dir(dir)
        .args(args)
        .env_remove("ELEVENLABS_API_KEY")
        .kill_on_drop(true)
        .output()
        .await
        .with_context(|| format!("Cannot run {bin}"))?;
    log.stdout.extend(&out.stdout);
    log.stderr.extend(&out.stderr);
    ensure!(out.status.success(), "{bin} failed: {}", out.status);
    Ok(out)
}
async fn ff(dir: &Path, args: &[&str], log: &mut Transcript) -> Result<Output> {
    let mut flags = vec!["-hide_banner", "-nostdin", "-y", "-loglevel", "error"];
    flags.extend(args);
    run(dir, "ffmpeg", &flags, log).await
}
async fn probe(dir: &Path, file: &str, log: &mut Transcript) -> Result<Value> {
    let output = run(
        dir,
        "ffprobe",
        &[
            "-v",
            "error",
            "-show_streams",
            "-show_format",
            "-of",
            "json",
            file,
        ],
        log,
    )
    .await?;
    Ok(serde_json::from_slice(&output.stdout)?)
}
fn duration(info: &Value) -> Result<f64> {
    let d: f64 = info["format"]["duration"]
        .as_str()
        .context("Missing duration")?
        .parse()?;
    ensure!(d.is_finite() && d > 0., "Invalid duration");
    Ok(d)
}

pub(super) fn voice_config(project: &Path, ctx: &Value) -> PathBuf {
    project
        .join("common/sound/voices")
        .join(if ctx["language"] == "ar" {
            "ar.json"
        } else {
            "en.json"
        })
}
fn words(a: &Value, offset: f64) -> Result<Vec<Value>> {
    let chars = a["characters"]
        .as_array()
        .context("Missing character alignment")?;
    let mut words = Vec::new();
    let mut text = String::new();
    let mut start = 0.;
    let mut end = 0.;
    for (i, c) in chars.iter().enumerate() {
        let ch = c.as_str().context("Invalid character")?;
        let from = a["character_start_times_seconds"][i]
            .as_f64()
            .context("Missing start")?
            + offset;
        let to = a["character_end_times_seconds"][i]
            .as_f64()
            .context("Missing end")?
            + offset;
        ensure!(to >= from && from >= offset, "Invalid alignment");
        if !ch.trim().is_empty() {
            if text.is_empty() {
                start = from;
            }
            text.push_str(ch);
            end = to;
        }
        if (ch.trim().is_empty() || i + 1 == chars.len()) && !text.is_empty() {
            words.push(json!({"text":text,"start":start,"end":end}));
            text.clear();
        }
    }
    ensure!(!words.is_empty(), "No aligned words");
    Ok(words)
}
pub(super) async fn voice(
    project: &Path,
    root: &Path,
    context: &Value,
    script: &VideoScript,
    log: &mut Transcript,
) -> Result<()> {
    let config: Value = serde_json::from_slice(&fs::read(voice_config(project, context))?)?;
    let id = config["voiceId"].as_str().context("No voiceId")?;
    ensure!(
        config["language"] == context["language"]
            && !id.is_empty()
            && id.bytes().all(|b| b.is_ascii_alphanumeric()),
        "Invalid voice config"
    );
    let key =
        std::env::var("ELEVENLABS_API_KEY").context("Set ELEVENLABS_API_KEY in .env.local")?;
    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .build()?;
    fs::create_dir_all(root.join("voice/lines"))?;
    let mut lines = vec![];
    let mut list = String::new();
    let mut offset = 0.;
    for (i, line) in script.lines.iter().enumerate() {
        let data: Value = client
            .post(format!(
                "https://api.elevenlabs.io/v1/text-to-speech/{id}/with-timestamps"
            ))
            .header("xi-api-key", &key)
            .json(&json!({"model_id":"eleven_v4","text":line.tts}))
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        let mp3 = format!("voice/lines/{:03}.mp3", i + 1);
        fs::write(
            root.join(&mp3),
            STANDARD.decode(
                data["audio_base64"]
                    .as_str()
                    .context("No ElevenLabs audio")?,
            )?,
        )?;
        let wav = format!("line-{i}.wav");
        ff(root, &["-i", &mp3, "-ar", "48000", "-ac", "1", &wav], log).await?;
        let end = offset + duration(&probe(root, &wav, log).await?)?;
        let aligned = words(&data["alignment"], offset)?;
        lines.push(json!({"id":line.id,"text":line.text,"start":offset,"end":end,"words":aligned}));
        list += &format!("file '{wav}'\n");
        offset = end;
    }
    fs::write(root.join("audio.txt"), list)?;
    ff(
        root,
        &[
            "-f",
            "concat",
            "-i",
            "audio.txt",
            "-c:a",
            "pcm_s16le",
            "voice/narration.wav",
        ],
        log,
    )
    .await?;
    fs::write(
        root.join("voice/timing.json"),
        serde_json::to_vec_pretty(
            &json!({"lines":lines,"duration":offset,"voiceId":id,"model":"eleven_v4"}),
        )?,
    )?;
    Ok(())
}
pub(super) fn build(source: &str, data: &Value) -> Result<String> {
    let mut env = minijinja::Environment::new();
    env.set_undefined_behavior(minijinja::UndefinedBehavior::Strict);
    env.set_auto_escape_callback(|_| minijinja::AutoEscape::Html);
    let source = env.render_str(source, data)?;
    let payload = serde_json::to_string(data)?.replace('<', "\\u003c");
    let script = format!("<script>window.SCENE={payload};</script>");
    if let Some((head, body)) = source.split_once("<head>") {
        Ok(format!("{head}<head>{script}{body}"))
    } else {
        Ok(format!("{script}{source}"))
    }
}
pub(super) fn custom(data: &Value) -> Result<String> {
    // Custom specs are data only. The runner owns markup, timing and styles.
    build(
        r#"<!doctype html><html lang="{{ language }}"><head><meta charset="utf-8"><style>body{margin:0;background:white;color:{{ brand.colors.ink }};font:56px sans-serif}section{position:absolute;text-align:center;color:{{ brand.colors.primary }}}</style></head>
 <body><main data-composition-id="custom" data-start="0" data-duration="{{ duration }}" data-width="1920" data-height="1080">{% for e in spec.elements %}<section dir="auto" style="left:{{e.x*100}}%;top:{{e.y*100}}%" data-start="{{e.start}}" data-duration="{{e.duration}}" data-track-index="{{loop.index}}">{{e.text}}</section>{% endfor %}</main></body></html>"#,
        data,
    )
}
pub(super) async fn render(
    root: &Path,
    inputs: &[String],
    outputs: &[String],
    log: &mut Transcript,
) -> Result<()> {
    fs::create_dir_all(root.join("renders"))?;
    let cli = std::env::var("HYPERFRAMES_BIN").unwrap_or_else(|_| "hyperframes".into());
    for (input, output) in inputs.iter().zip(outputs) {
        let dir = input.strip_suffix("/index.html").context("Invalid scene")?;
        let path = root.join(output);
        run(
            root,
            &cli,
            &[
                "render",
                dir,
                "--output",
                path.to_str().context("Invalid path")?,
                "--fps",
                "30",
                "--refuse-outside-files",
                "--quiet",
            ],
            log,
        )
        .await?;
    }
    Ok(())
}
fn stamp(t: f64) -> String {
    let ms = (t * 1000.).round() as u64;
    format!(
        "{:02}:{:02}:{:02}.{:03}",
        ms / 3600000,
        ms / 60000 % 60,
        ms / 1000 % 60,
        ms % 1000
    )
}
fn captions(timing: &Value) -> Result<String> {
    let mut out = String::from("WEBVTT\n\n");
    for l in timing["lines"].as_array().context("Missing lines")? {
        let w = l["words"].as_array().context("Missing words")?;
        let start = w.first().context("Empty cue")?["start"]
            .as_f64()
            .context("start")?;
        let end = w.last().unwrap()["end"].as_f64().context("end")?;
        let text = l["text"]
            .as_str()
            .context("Missing caption")?
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;");
        ensure!(end > start, "Invalid cue");
        out += &format!("{} --> {}\n{text}\n\n", stamp(start), stamp(end));
    }
    Ok(out)
}
pub(super) async fn assemble(
    project: &Path,
    root: &Path,
    count: usize,
    log: &mut Transcript,
) -> Result<()> {
    let list: String = (1..=count)
        .map(|i| format!("file 'renders/scene-{i:02}.mp4'\n"))
        .collect();
    fs::write(root.join("video.txt"), list)?;
    let timing: Value = serde_json::from_slice(&fs::read(root.join("voice/timing.json"))?)?;
    fs::write(root.join("captions.vtt"), captions(&timing)?)?;
    let mut args = vec![
        "-f",
        "concat",
        "-i",
        "video.txt",
        "-i",
        "voice/narration.wav",
    ];
    let music = project.join("common/sound/music/bed.mp3");
    let mix = if music.is_file() {
        args.extend([
            "-stream_loop",
            "-1",
            "-i",
            music.to_str().context("Invalid music path")?,
        ]);
        "[1:a]loudnorm=I=-16:TP=-1.5:LRA=7[v];[2:a]volume=-36dB[m];[v][m]amix=inputs=2:duration=first:normalize=0,alimiter=limit=0.87:level=false[a]"
    } else {
        "[1:a]loudnorm=I=-16:TP=-1.5:LRA=7[a]"
    };
    args.extend([
        "-filter_complex",
        mix,
        "-map",
        "0:v:0",
        "-map",
        "[a]",
        "-c:v",
        "copy",
        "-c:a",
        "aac",
        "-ar",
        "48000",
        "-movflags",
        "+faststart",
        "video.mp4",
    ]);
    ff(root, &args, log).await?;
    ff(
        root,
        &[
            "-i",
            "video.mp4",
            "-frames:v",
            "1",
            "-q:v",
            "2",
            "thumb.jpg",
        ],
        log,
    )
    .await?;
    Ok(())
}
pub(super) async fn qa(root: &Path, log: &mut Transcript) -> Result<Vec<String>> {
    let info = probe(root, "video.mp4", log).await?;
    let seconds = duration(&info)?;
    let streams = info["streams"].as_array().context("Missing streams")?;
    let mut warnings = vec![];
    if seconds > 240. {
        warnings.push("H1: Video exceeds 240 seconds".into());
    }
    if !streams.iter().any(|s| {
        s["codec_type"] == "video"
            && s["width"] == 1920
            && s["height"] == 1080
            && s["r_frame_rate"] == "30/1"
    }) {
        warnings.push("H1: Expected 1920×1080 at 30 fps".into());
    }
    if !streams.iter().any(|s| s["codec_type"] == "audio") {
        warnings.push("H1: Missing audio".into());
    } else {
        let audio = run(
            root,
            "ffmpeg",
            &[
                "-hide_banner",
                "-nostdin",
                "-i",
                "video.mp4",
                "-vn",
                "-af",
                "silencedetect=n=-50dB:d=2.0001",
                "-f",
                "null",
                "-",
            ],
            log,
        )
        .await?;
        if String::from_utf8_lossy(&audio.stderr).contains("silence_start:") {
            warnings.push("H1: Narration has a silent gap over two seconds".into());
        }
    }
    let rows = ((seconds / 10.).ceil() as usize).div_ceil(4).max(1);
    let filter = format!(
        "select='isnan(prev_selected_t)+gte(t-prev_selected_t,10)',scale=480:270,tile=4x{rows}"
    );
    ff(
        root,
        &[
            "-i",
            "video.mp4",
            "-vf",
            &filter,
            "-frames:v",
            "1",
            "contact.jpg",
        ],
        log,
    )
    .await?;
    Ok(warnings)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn alignment_offsets_and_cues() {
        let aligned=words(&json!({"characters":["أ","ب"," ","C"],"character_start_times_seconds":[0.0,0.1,0.2,0.3],"character_end_times_seconds":[0.1,0.2,0.3,0.4]}),60.).unwrap();
        assert_eq!(aligned[0]["text"], "أب");
        assert_eq!(aligned[1]["start"], 60.3);
        let text = captions(&json!({"lines":[{"words":aligned,"text":"أب <C>"}]})).unwrap();
        assert!(text.contains("00:01:00.000 --> 00:01:00.400\nأب &lt;C&gt;"));
        assert!(words(&json!({"characters":["a"]}), 0.).is_err());
    }
    #[test]
    fn template_is_repeatable_and_treats_slots_as_data() {
        let source =
            "<html><head></head><body>{{slots.title}} {{duration}} {{brand.color}}</body></html>";
        let data = json!({"slots":{"title":"</script><script>bad</script>"},"duration":6,"brand":{"color":"blue"}});
        let rendered = build(source, &data).unwrap();
        assert_eq!(rendered, build(source, &data).unwrap());
        assert!(rendered.contains("6 blue") && !rendered.contains("<script>bad"));
    }
}
