//! Video media stages. Only repository templates can supply executable HTML.
use super::pages::Transcript;
use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use school_core::video::VideoScript;
use serde_json::{Value, json};
use std::{
    fs,
    hash::Hasher,
    path::{Path, PathBuf},
    process::Output,
};
use tokio::process::Command;

async fn run(dir: &Path, bin: &str, args: &[&str], log: &mut Transcript) -> Result<Output> {
    let out = Command::new(bin)
        .current_dir(dir)
        .args(args)
        .env_remove("ELEVENLABS_API_KEY")
        .env_remove("MINIMAX_API_KEY")
        .env_remove("HIGGSFIELD_API_KEY")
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
/// A pause under two seconds keeps the H1 silence gate meaningful.
const MAX_PAUSE: f64 = 1.5;

/// Optional `settings`, `tempo` and `pauseSec` in a voice file set the delivery.
fn delivery(config: &Value) -> Result<(f64, f64)> {
    let number = |key: &str, default: f64| match &config[key] {
        Value::Null => Ok(default),
        v => v.as_f64().with_context(|| format!("Invalid {key}")),
    };
    let (tempo, pause) = (number("tempo", 1.)?, number("pauseSec", 0.)?);
    ensure!((0.7..=1.3).contains(&tempo), "tempo outside 0.7 to 1.3");
    ensure!((0. ..=MAX_PAUSE).contains(&pause), "Invalid pauseSec");
    Ok((tempo, pause))
}
/// With `wordsPerSec` the speed follows a speaking rate, so any voice sounds the same pace (M1).
/// `words` and `speech` are the word count and seconds of speech of the unslowed lines.
fn tempo_for(config: &Value, fixed: f64, words: usize, speech: f64) -> Result<f64> {
    let Some(target) = config.get("wordsPerSec").filter(|v| !v.is_null()) else {
        return Ok(fixed);
    };
    let target = target.as_f64().context("Invalid wordsPerSec")?;
    ensure!((0.8..=3.).contains(&target), "wordsPerSec outside 0.8 to 3");
    ensure!(words > 0 && speech > 0., "No speech to measure");
    Ok((target * speech / words as f64).clamp(0.7, 1.3))
}
/// Arabic letters without short vowels, with the forms of alef, ya and ta marbuta merged.
pub(super) fn plain(word: &str) -> String {
    word.chars()
        .filter_map(|c| match c {
            '\u{064B}'..='\u{0652}' | '\u{0670}' | '\u{0640}' => None,
            'أ' | 'إ' | 'آ' | 'ٱ' => Some('ا'),
            'ى' | 'ئ' => Some('ي'),
            'ة' => Some('ه'),
            'ؤ' => Some('و'),
            c if c.is_alphanumeric() => Some(c),
            _ => None,
        })
        .collect()
}
/// Spellings from `common/sound/pronunciation/<language>.json` that make the voice say a word right (M4).
/// A rule matches the plain word, also after the prefixes و ف ب ل ك and ال. A rule written with vowels
/// matches only that exact word, so "جِدْ" (find) leaves "وَجَدَ" and "جَدّ" alone.
fn pronounce(tts: &str, rules: &[(String, String)]) -> String {
    let voweled = |w: &str| w.chars().any(|c| ('\u{064B}'..='\u{0652}').contains(&c));
    tts.split(' ')
        .map(|token| {
            let core = token.trim_matches(|c: char| {
                !c.is_alphabetic() && !('\u{064B}'..='\u{0652}').contains(&c)
            });
            let bare = plain(core);
            for (word, say) in rules {
                if voweled(word) {
                    if core == word {
                        return token.replacen(core, say, 1);
                    }
                    continue;
                }
                if let Some(prefix) = bare.strip_suffix(word.as_str())
                    && [
                        "", "و", "ف", "ب", "ل", "ك", "ال", "وال", "فال", "بال", "كال", "لل", "ولل",
                    ]
                    .contains(&prefix)
                {
                    // Keep the token's own prefix letters and punctuation around the new spelling.
                    let letters = prefix.chars().count();
                    let mut cut = String::new();
                    let mut n = 0;
                    for c in core.chars() {
                        if !plain(&c.to_string()).is_empty() {
                            if n == letters {
                                break;
                            }
                            n += 1;
                        }
                        cut.push(c);
                    }
                    return token.replacen(core, &format!("{cut}{say}"), 1);
                }
            }
            token.to_owned()
        })
        .collect::<Vec<_>>()
        .join(" ")
}
fn pronunciation(project: &Path, language: &str) -> Result<Vec<(String, String)>> {
    let file = project
        .join("common/sound/pronunciation")
        .join(format!("{language}.json"));
    if !file.is_file() {
        return Ok(vec![]);
    }
    let data: Value = serde_json::from_slice(&fs::read(file)?)?;
    data["words"]
        .as_array()
        .context("Pronunciation file needs words")?
        .iter()
        .map(|w| {
            let word = w["word"].as_str().context("Missing word")?.trim();
            let word = if word.chars().any(|c| ('\u{064B}'..='\u{0652}').contains(&c)) {
                word.to_owned()
            } else {
                plain(word)
            };
            let say = w["say"].as_str().context("Missing say")?.trim().to_owned();
            ensure!(
                !word.is_empty() && !say.is_empty() && !say.contains(char::is_whitespace),
                "Invalid pronunciation rule"
            );
            Ok((word, say))
        })
        .collect()
}

/// `stretch` is the output length of one second of the original speech.
fn words(a: &Value, offset: f64, stretch: f64) -> Result<Vec<Value>> {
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
            * stretch
            + offset;
        let to = a["character_end_times_seconds"][i]
            .as_f64()
            .context("Missing end")?
            * stretch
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
/// A line already spoken in the last version: its text, its audio and its words at the voice's own speed.
pub(super) struct Recorded {
    spoken: String,
    voice: String,
    mp3: Vec<u8>,
    words: Vec<Value>,
}
/// Read the lines of an earlier `voice/timing.json`. `mp3` gives the saved audio of the n-th line.
pub(super) fn recorded(timing: &Value, mp3: impl Fn(usize) -> Option<Vec<u8>>) -> Vec<Recorded> {
    let (Some(tempo), Some(voice), Some(lines)) = (
        timing["tempo"].as_f64(),
        timing["voiceId"].as_str(),
        timing["lines"].as_array(),
    ) else {
        return vec![];
    };
    lines
        .iter()
        .enumerate()
        .filter_map(|(i, line)| {
            let start = line["start"].as_f64()?;
            let words = line["words"]
                .as_array()?
                .iter()
                .map(|w| {
                    let raw = |k: &str| Some((w[k].as_f64()? - start) * tempo);
                    Some(json!({"text":w["text"],"start":raw("start")?,"end":raw("end")?}))
                })
                .collect::<Option<Vec<_>>>()?;
            (!words.is_empty()).then_some(Recorded {
                spoken: line["spoken"].as_str()?.to_owned(),
                voice: voice.to_owned(),
                mp3: mp3(i + 1)?,
                words,
            })
        })
        .collect()
}
pub(super) async fn voice(
    project: &Path,
    root: &Path,
    context: &Value,
    script: &VideoScript,
    previous: &[Recorded],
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
    let (fixed, pause) = delivery(&config)?;
    let rules = pronunciation(project, context["language"].as_str().unwrap_or_default())?;
    let key =
        std::env::var("ELEVENLABS_API_KEY").context("Set ELEVENLABS_API_KEY in .env.local")?;
    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .build()?;
    fs::create_dir_all(root.join("voice/lines"))?;
    let mut said = vec![];
    for (i, line) in script.lines.iter().enumerate() {
        let spoken = pronounce(&line.tts, &rules);
        let mp3 = format!("voice/lines/{:03}.mp3", i + 1);
        // An unchanged line keeps its approved recording; the voice differs from take to take.
        if let Some(old) = previous
            .iter()
            .find(|r| r.spoken == spoken && r.voice == id)
        {
            fs::write(root.join(&mp3), &old.mp3)?;
            said.push((spoken, old.words.clone()));
            continue;
        }
        let mut request = json!({"model_id":"eleven_v4","text":spoken});
        if config["settings"].is_object() {
            request["voice_settings"] = config["settings"].clone();
        }
        let data: Value = client
            .post(format!(
                "https://api.elevenlabs.io/v1/text-to-speech/{id}/with-timestamps"
            ))
            .header("xi-api-key", &key)
            .json(&request)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        fs::write(
            root.join(&mp3),
            STANDARD.decode(
                data["audio_base64"]
                    .as_str()
                    .context("No ElevenLabs audio")?,
            )?,
        )?;
        said.push((spoken, words(&data["alignment"], 0., 1.)?));
    }
    // Measure the voice before slowing it, so the pace does not depend on which voice is set.
    let (mut count, mut speech) = (0, 0.);
    for (_, w) in &said {
        count += w.len();
        speech +=
            w.last().unwrap()["end"].as_f64().unwrap_or(0.) - w[0]["start"].as_f64().unwrap_or(0.);
    }
    let tempo = tempo_for(&config, fixed, count, speech)?;
    let mut lines = vec![];
    let mut list = String::new();
    let mut offset = 0.;
    for (i, (line, (spoken, spoken_words))) in script.lines.iter().zip(&said).enumerate() {
        let mp3 = format!("voice/lines/{:03}.mp3", i + 1);
        let wav = format!("line-{i}.wav");
        // The model ignores a speed setting, so slow the speech here at the same pitch.
        // The pause belongs to its line, so the next scene opens on its first word.
        let gap = line.pause_sec.unwrap_or(pause).clamp(0., MAX_PAUSE);
        let filter = format!("atempo={tempo},apad=pad_dur={gap}");
        ff(
            root,
            &["-i", &mp3, "-af", &filter, "-ar", "48000", "-ac", "1", &wav],
            log,
        )
        .await?;
        let end = offset + duration(&probe(root, &wav, log).await?)?;
        let aligned = spoken_words
            .iter()
            .map(|w| {
                let place = |k: &str| w[k].as_f64().unwrap_or(0.) / tempo + offset;
                json!({"text":w["text"],"start":place("start"),"end":place("end")})
            })
            .collect::<Vec<_>>();
        lines.push(json!({"id":line.id,"text":line.text,"spoken":spoken,"start":offset,"end":end,"words":aligned}));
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
            &json!({"lines":lines,"duration":offset,"voiceId":id,"model":"eleven_v4","tempo":tempo,"wordsPerSec":count as f64 / speech * tempo}),
        )?,
    )?;
    Ok(())
}
pub(super) fn build(source: &str, data: &Value) -> Result<String> {
    let mut env = minijinja::Environment::new();
    env.set_undefined_behavior(minijinja::UndefinedBehavior::Strict);
    env.set_auto_escape_callback(|_| minijinja::AutoEscape::Html);
    // Kit templates get offline fonts and KaTeX as `assets`; window.SCENE stays data only.
    let mut scope = data.clone();
    if let Some(map) = scope.as_object_mut() {
        map.insert("assets".into(), school_core::render::scene_assets());
    }
    let source = env.render_str(source, &scope)?;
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
#[derive(Default)]
pub(super) struct Budget {
    blender: u64,
    ai: u64,
    longest: u64,
}
impl Budget {
    pub(super) fn add(&mut self, engine: &str, frames: u64) {
        match engine {
            "blender" => self.blender += frames,
            "aivideo" => {
                self.ai += frames;
                self.longest = self.longest.max(frames);
            }
            _ => {}
        }
    }
    pub(super) fn check(&self, total: u64) -> Result<()> {
        ensure!(total > 0, "Missing video frames");
        ensure!(
            self.blender * 5 <= total * 2,
            "E2: 3D exceeds 40% of video ({} of {total} frames)",
            self.blender
        );
        ensure!(
            self.longest <= 180 && self.ai * 5 <= total,
            "E3: AI clips exceed six seconds each or 20% of video"
        );
        Ok(())
    }
}

fn frames(info: &Value) -> Result<u64> {
    let stream = info["streams"]
        .as_array()
        .context("No streams")?
        .iter()
        .find(|s| s["codec_type"] == "video")
        .context("No video")?;
    ensure!(
        stream["r_frame_rate"] == "30/1",
        "Expected 30 fps for scene accounting"
    );
    Ok(stream["nb_frames"]
        .as_str()
        .context("Missing frame count")?
        .parse()?)
}

async fn hyperframes(
    root: &Path,
    dir: &str,
    path: &Path,
    format: &str,
    log: &mut Transcript,
) -> Result<()> {
    let cli = std::env::var("HYPERFRAMES_BIN").unwrap_or_else(|_| "hyperframes".into());
    run(
        root,
        &cli,
        &[
            "render",
            dir,
            "--output",
            path.to_str().context("Invalid path")?,
            "--format",
            format,
            "--fps",
            "30",
            "--refuse-outside-files",
            "--quiet",
        ],
        log,
    )
    .await?;
    Ok(())
}

// Render a transparent HyperFrames layer so all text, including Arabic, stays in HTML.
async fn composite(
    root: &Path,
    dir: &str,
    base: &[&str],
    output: &str,
    count: u64,
    log: &mut Transcript,
) -> Result<()> {
    let overlay = root.join("overlay.mov");
    hyperframes(root, dir, &overlay, "mov", log).await?;
    let n = count.to_string();
    let mut args = base.to_vec();
    args.extend(["-i","overlay.mov","-filter_complex",
        "[0:v]fps=30,scale=1920:1080:force_original_aspect_ratio=increase,crop=1920:1080,setsar=1[bg];[bg][1:v]overlay=0:0:repeatlast=1,format=yuv420p[v]",
        "-map","[v]","-an","-frames:v",&n,"-c:v","libx264","-crf","16",output]);
    ff(root, &args, log).await?;
    fs::remove_file(overlay)?;
    ensure!(
        frames(&probe(root, output, log).await?)? == count,
        "Incomplete scene render"
    );
    Ok(())
}

async fn blender(
    project: &Path,
    root: &Path,
    dir: &str,
    output: &str,
    spec: &Value,
    log: &mut Transcript,
) -> Result<bool> {
    let model = spec["model"].as_str().context("Missing Blender model")?;
    let count = spec["frames"].as_u64().context("Missing frame count")?;
    if !project
        .join(format!("engines/blender/kit/{model}.py"))
        .is_file()
    {
        composite(
            root,
            dir,
            &["-f", "lavfi", "-i", "color=c=0xe5efff:s=1920x1080:r=30"],
            output,
            count,
            log,
        )
        .await?;
        return Ok(false);
    }
    let bin = std::env::var("BLENDER_BIN").unwrap_or_else(|_| "blender".into());
    let spec_path = root.join(dir).join("scene.json").canonicalize()?;
    run(
        project,
        &bin,
        &[
            "-b",
            "-P",
            "engines/blender/render_scene.py",
            "--",
            spec_path.to_str().context("Invalid scene path")?,
        ],
        log,
    )
    .await?;
    let frames_dir = root.join(dir).join("frames");
    // Blender may return zero even on a Python exception.
    ensure!(
        frames_dir.join(format!("frame-{count:04}.png")).is_file(),
        "Blender did not finish the scene"
    );
    let input = format!("{dir}/frames/frame-%04d.png");
    composite(
        root,
        dir,
        &["-framerate", "30", "-start_number", "1", "-i", &input],
        output,
        count,
        log,
    )
    .await?;
    fs::remove_dir_all(frames_dir)?;
    Ok(true)
}

pub(super) async fn render(
    work: &super::Work<'_>,
    project: &Path,
    root: &Path,
    outputs: &[String],
    log: &mut Transcript,
) -> Result<Vec<String>> {
    fs::create_dir_all(root.join("renders"))?;
    let mut warnings = vec![];
    for (i, output) in outputs.iter().enumerate() {
        let dir = format!("scenes/scene-{:02}", i + 1);
        let file = root.join(&dir).join("scene.json");
        if !file.exists() {
            hyperframes(root, &dir, &root.join(output), "mp4", log).await?;
            continue;
        }
        let spec: Value = serde_json::from_slice(&fs::read(file)?)?;
        match spec["engine"].as_str() {
            Some("blender") => {
                if !blender(project, root, &dir, output, &spec, log).await? {
                    warnings.push(format!(
                        "Scene {} uses a stub render. Missing Blender kit for {}.",
                        i + 1,
                        spec["model"]
                    ));
                }
            }
            Some("aivideo") => {
                let prompt = spec["slots"]["prompt"].as_str().context("Missing prompt")?;
                let count = spec["frames"].as_u64().context("Missing frames")?;
                super::aivideo::generate(work, prompt, &root.join("clip.mp4")).await?;
                composite(root, &dir, &["-i", "clip.mp4"], output, count, log).await?;
            }
            _ => anyhow::bail!("Unexpected engine"),
        }
    }
    Ok(warnings)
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
/// A subject kit can turn subtitles off in `kit.json`.
pub(super) fn subtitles(project: &Path, group: &str) -> Result<bool> {
    let file = project
        .join("engines/hyperframes/kits")
        .join(group)
        .join("kit.json");
    if !file.is_file() {
        return Ok(true);
    }
    let kit: Value = serde_json::from_slice(&fs::read(file)?)?;
    Ok(kit["subtitles"] != false)
}
/// Captions are plain text, so drop the `$` that marks maths in the script.
fn captions(timing: &Value, offset: f64) -> Result<String> {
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
            .replace('$', "")
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;");
        ensure!(end > start, "Invalid cue");
        out += &format!(
            "{} --> {}\n{text}\n\n",
            stamp(start + offset),
            stamp(end + offset)
        );
    }
    Ok(out)
}
pub(super) const INTRO: f64 = 4.;
/// Seconds of logo at the start of a video made under these criteria.
pub(super) fn opening(criteria: i64) -> f64 {
    match criteria {
        ..6 => 0.,
        6..9 => 2.4,
        _ => INTRO,
    }
}
/// The platform logo that opens every video (B1), with its sound. Blender makes both once; the files in
/// `data/work/brand` are reused until the logo, the colours or the scene change. Skipped when the project has no logo.
async fn intro(project: &Path, root: &Path, log: &mut Transcript) -> Result<bool> {
    let sources = [
        "engines/blender/logo_intro.py",
        "common/brand/logo.svg",
        "common/brand/brand.json",
    ];
    if sources.iter().any(|f| !project.join(f).is_file()) {
        return Ok(false);
    }
    let mut hash = std::hash::DefaultHasher::new();
    for file in sources {
        hash.write(&fs::read(project.join(file))?);
    }
    let cache = project.join("data/work/brand");
    let clip = cache.join(format!("logo-intro-{:016x}.mp4", hash.finish()));
    let sound = clip.with_extension("wav");
    fs::create_dir_all(root.join("renders"))?;
    if !clip.is_file() || !sound.is_file() {
        fs::create_dir_all(&cache)?;
        let count = (INTRO * 30.).round() as u64;
        let n = count.to_string();
        let frames_dir = root.join("intro-frames");
        fs::create_dir_all(&frames_dir)?;
        let frames_dir = frames_dir.canonicalize()?;
        let bin = std::env::var("BLENDER_BIN").unwrap_or_else(|_| "blender".into());
        let [scene, logo, brand] = sources;
        run(
            project,
            &bin,
            &[
                "-b",
                "--factory-startup",
                "-P",
                scene,
                "--",
                logo,
                brand,
                frames_dir.to_str().context("Invalid path")?,
                &n,
            ],
            log,
        )
        .await?;
        // Blender may return zero even on a Python exception.
        ensure!(
            frames_dir.join(format!("frame-{count:04}.png")).is_file()
                && frames_dir.join("sound.wav").is_file(),
            "Blender did not finish the logo opening"
        );
        // The last quarter second brightens into the page colour of the lesson scenes.
        let filter = format!(
            "fade=t=out:st={}:d=0.25:color=0xF5FAFF,scale=out_color_matrix=bt709:out_range=tv,format=yuv420p",
            INTRO - 0.25
        );
        // Same encoding as the HyperFrames scenes, because the clips are joined without encoding again.
        ff(
            root,
            &[
                "-framerate",
                "30",
                "-i",
                "intro-frames/frame-%04d.png",
                "-vf",
                &filter,
                "-c:v",
                "libx264",
                "-profile:v",
                "high",
                "-level",
                "4.0",
                "-bf",
                "0",
                "-crf",
                "16",
                "-color_range",
                "tv",
                "-colorspace",
                "bt709",
                "-color_trc",
                "bt709",
                "-color_primaries",
                "bt709",
                "-video_track_timescale",
                "15360",
                "renders/intro.mp4",
            ],
            log,
        )
        .await?;
        let part = clip.with_extension("part");
        for (from, to) in [
            (frames_dir.join("sound.wav"), &sound),
            (root.join("renders/intro.mp4"), &clip),
        ] {
            fs::copy(from, &part)?;
            fs::rename(&part, to)?;
        }
        fs::remove_dir_all(frames_dir)?;
    }
    fs::copy(clip, root.join("renders/intro.mp4"))?;
    fs::copy(sound, root.join("renders/intro.wav"))?;
    Ok(true)
}
pub(super) async fn assemble(
    project: &Path,
    root: &Path,
    count: usize,
    subtitles: bool,
    log: &mut Transcript,
) -> Result<()> {
    let logo = intro(project, root, log).await?;
    let offset = if logo { INTRO } else { 0. };
    let list: String = logo
        .then(|| "file 'renders/intro.mp4'\n".to_owned())
        .into_iter()
        .chain((1..=count).map(|i| format!("file 'renders/scene-{i:02}.mp4'\n")))
        .collect();
    fs::write(root.join("video.txt"), list)?;
    let timing: Value = serde_json::from_slice(&fs::read(root.join("voice/timing.json"))?)?;
    let cues = if subtitles {
        captions(&timing, offset)?
    } else {
        "WEBVTT\n\nNOTE No subtitles for this subject\n".into()
    };
    fs::write(root.join("captions.vtt"), cues)?;
    let mut args = vec![
        "-f",
        "concat",
        "-i",
        "video.txt",
        "-i",
        "voice/narration.wav",
    ];
    let music = project.join("common/sound/music/bed.mp3");
    let mut inputs = 2;
    let mut mix = "[1:a]loudnorm=I=-16:TP=-2.5:LRA=7[v]".to_owned();
    if logo {
        args.extend(["-i", "renders/intro.wav"]);
        // One after the other: delaying the narration instead makes ffmpeg lose its timestamps.
        mix = format!(
            "[{inputs}:a]apad,atrim=0:{INTRO},aformat=sample_rates=48000:channel_layouts=mono[c];[1:a]loudnorm=I=-16:TP=-2.5:LRA=7,aformat=sample_rates=48000:channel_layouts=mono[n];[c][n]concat=n=2:v=0:a=1[v]"
        );
        inputs += 1;
    }
    if music.is_file() {
        args.extend([
            "-stream_loop",
            "-1",
            "-i",
            music.to_str().context("Invalid music path")?,
        ]);
        mix += &format!(
            ";[{inputs}:a]volume=-36dB[m];[v][m]amix=inputs=2:duration=first:normalize=0,alimiter=limit=0.75:level=false[a]"
        );
    } else {
        mix += ";[v]anull[a]";
    }
    args.extend([
        "-filter_complex",
        &mix,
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
    // The first frame is still animating in. Use a settled one from the hook.
    let poster =
        offset + ((duration(&probe(root, "video.mp4", log).await?)? - offset) / 4.).min(3.);
    ff(
        root,
        &[
            "-ss",
            &format!("{poster:.3}"),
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
/// Frames for the contact sheet: the finished logo, the hook, one every 8 s, and the end card.
fn sheet_times(seconds: f64) -> Vec<f64> {
    let last = ((seconds - 3.) * 10.).round() / 10.;
    let mut times = vec![INTRO - 0.7, INTRO + 1.6];
    times.extend(
        (1..)
            .map(|i| f64::from(i) * 8.)
            .take_while(|t| *t < last - 1.),
    );
    times.push(last);
    times.retain(|t| *t > 0. && *t < seconds);
    times.sort_by(f64::total_cmp);
    times.dedup();
    times
}
pub(super) async fn qa(
    root: &Path,
    route: &school_core::video::VideoRoute,
    log: &mut Transcript,
) -> Result<(Vec<String>, String)> {
    let info = probe(root, "video.mp4", log).await?;
    let seconds = duration(&info)?;
    let streams = info["streams"].as_array().context("Missing streams")?;
    let mut warnings = vec![];
    let mut budget = Budget::default();
    for (idx, scene) in route.scenes.iter().enumerate() {
        if let Some(engine @ ("blender" | "aivideo")) = scene.engine.as_deref() {
            let path = format!("renders/scene-{:02}.mp4", idx + 1);
            budget.add(engine, frames(&probe(root, &path, log).await?)?);
        }
    }
    if budget.blender + budget.ai > 0
        && let Err(issue) = budget.check(frames(&info)?)
    {
        warnings.push(issue.to_string());
    }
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
    let times = sheet_times(seconds);
    let pick = times
        .iter()
        .map(|t| format!("lt(prev_t,{t})*gte(t,{t})"))
        .collect::<Vec<_>>()
        .join("+");
    let filter = format!(
        "select='{pick}',scale=480:270,tile=4x{}",
        times.len().div_ceil(4).max(1)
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
    let times: Vec<_> = times.iter().map(f64::to_string).collect();
    Ok((warnings, times.join(", ")))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn contact_sheet_shows_the_logo_the_hook_and_the_end_card() {
        let times = sheet_times(215.87);
        assert_eq!(times[..3], [3.3, 5.6, 8.]);
        assert_eq!(times.last(), Some(&212.9));
        assert!(times.windows(2).all(|t| t[1] - t[0] <= 9.));
        assert!(sheet_times(5.).iter().all(|t| (0. ..5.).contains(t)));
    }
    #[test]
    fn notes_on_older_videos_use_their_own_opening() {
        assert_eq!([5, 6, 8, 9].map(opening), [0., 2.4, 2.4, INTRO]);
    }
    #[test]
    fn earlier_recordings_keep_their_own_speed() {
        let timing = json!({"tempo":1.25,"voiceId":"v","lines":[
            {"spoken":"a b","start":10.,"end":13.,"words":[{"text":"a","start":10.,"end":10.8},{"text":"b","start":11.6,"end":12.4}]},
            {"spoken":"lost","start":13.,"end":14.,"words":[{"text":"lost","start":13.,"end":14.}]}]});
        let lines = recorded(&timing, |n| (n == 1).then(|| vec![1]));
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].spoken, "a b");
        assert!((lines[0].words[1]["end"].as_f64().unwrap() - 3.).abs() < 1e-9);
        assert!(recorded(&json!({}), |_| None).is_empty());
    }
    #[test]
    fn alignment_offsets_and_cues() {
        let aligned=words(&json!({"characters":["أ","ب"," ","C"],"character_start_times_seconds":[0.0,0.1,0.2,0.3],"character_end_times_seconds":[0.1,0.2,0.3,0.4]}),60.,1.).unwrap();
        assert_eq!(aligned[0]["text"], "أب");
        assert_eq!(aligned[1]["start"], 60.3);
        let text = captions(&json!({"lines":[{"words":aligned,"text":"أب <C>"}]}), 0.).unwrap();
        assert!(text.contains("00:01:00.000 --> 00:01:00.400\nأب &lt;C&gt;"));
        assert!(words(&json!({"characters":["a"]}), 0., 1.).is_err());
    }
    #[test]
    fn delivery_slows_words_and_rejects_bad_settings() {
        let (tempo, pause) = delivery(&json!({"tempo":0.8,"pauseSec":0.7})).unwrap();
        let aligned = words(
            &json!({"characters":["a","b"],"character_start_times_seconds":[0.4,0.8],"character_end_times_seconds":[0.8,1.2]}),
            10.,
            1. / tempo,
        )
        .unwrap();
        assert_eq!((aligned[0]["start"].as_f64(), pause), (Some(10.5), 0.7));
        assert!((aligned[0]["end"].as_f64().unwrap() - 11.5).abs() < 1e-9);
        assert_eq!(delivery(&json!({})).unwrap(), (1., 0.));
        for bad in [
            json!({"tempo":0.2}),
            json!({"tempo":"slow"}),
            json!({"pauseSec":3}),
        ] {
            assert!(delivery(&bad).is_err());
        }
    }
    #[test]
    fn pace_follows_the_speaking_rate_and_words_get_their_spelling() {
        let config = json!({"wordsPerSec":1.4});
        // 140 words in 120 s of speech is 1.17 words/s, so speed up by 1.2.
        assert!((tempo_for(&config, 0.9, 140, 120.).unwrap() - 1.2).abs() < 1e-9);
        assert_eq!(tempo_for(&json!({}), 0.9, 140, 120.).unwrap(), 0.9);
        assert!(tempo_for(&json!({"wordsPerSec":5}), 1., 1, 1.).is_err());
        assert_eq!(plain("مُزارِعٌ"), "مزارع");
        let rules = vec![("مزارع".to_owned(), "مُوزارِع".to_owned())];
        assert_eq!(
            pronounce("جَمَعَ مُزارِعٌ، والمُزارِعُ فرِح", &rules),
            "جَمَعَ مُوزارِع، والمُوزارِع فرِح"
        );
        let find = [("جِدْ".to_owned(), "جِدْ،".to_owned())];
        assert_eq!(
            pronounce("جِدْ قيمةَ إكس. وَجَدَ جَدّي", &find),
            "جِدْ، قيمةَ إكس. وَجَدَ جَدّي"
        );
        assert_eq!(pronounce("زارع", &rules), "زارع");
    }
    #[test]
    fn captions_are_plain_text_and_a_kit_can_turn_them_off() {
        let line = json!({"lines":[{"text":"$X + 25 = 128$","words":[{"start":0,"end":1}]}]});
        assert!(captions(&line, 0.).unwrap().contains("\nX + 25 = 128\n"));
        let dir = tempfile::tempdir().unwrap();
        let kit = dir.path().join("engines/hyperframes/kits/math");
        fs::create_dir_all(&kit).unwrap();
        assert!(subtitles(dir.path(), "math").unwrap());
        fs::write(kit.join("kit.json"), r#"{"subtitles":false}"#).unwrap();
        assert!(!subtitles(dir.path(), "math").unwrap());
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
    #[test]
    fn limits_include_exact_boundary_and_reject_one_extra_frame() {
        let mut budget = Budget::default();
        budget.add("blender", 130);
        budget.add("blender", 270);
        budget.add("aivideo", 180);
        budget.add("aivideo", 20);
        assert!(budget.check(1000).is_ok());
        budget.add("blender", 1);
        assert!(budget.check(1000).is_err());
        let mut ai = Budget::default();
        ai.add("aivideo", 181);
        assert!(ai.check(1000).is_err());
        let mut ai = Budget::default();
        ai.add("aivideo", 100);
        ai.add("aivideo", 101);
        assert!(ai.check(1000).is_err());
    }

    #[tokio::test]
    #[ignore = "requires Blender, HyperFrames, ffmpeg and ffprobe"]
    async fn physics_composite_and_qa() -> Result<()> {
        let project = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .canonicalize()?;
        let scratch = project.join("data/work");
        fs::create_dir_all(&scratch)?;
        let tmp = tempfile::tempdir_in(scratch)?;
        let root = tmp.path();
        for path in [
            "engines/blender/kit",
            "scenes/scene-01",
            "scenes/scene-02",
            "voice",
            "renders",
        ] {
            fs::create_dir_all(root.join(path))?;
        }
        fs::copy(
            project.join("engines/blender/render_scene.py"),
            root.join("engines/blender/render_scene.py"),
        )?;
        fs::write(
            root.join("engines/blender/kit/motion.py"),
            r#"
import bpy
def build(scene,spec):
    scene.render.engine = "BLENDER_WORKBENCH"
    scene.display.shading.background_type = "VIEWPORT"
    scene.display.shading.background_color = (0.94,0.97,1)
    scene.display.shading.color_type = "OBJECT"
    bpy.ops.object.camera_add(location=(0,0,9))
    scene.camera = bpy.context.object
    bpy.ops.mesh.primitive_uv_sphere_add()
    ball = bpy.context.object
    ball.color = (0.02,0.19,0.9,1)
    for frame,pos in [(1,(-1,0,0)),(spec["frames"],(1,0,2))]:
        ball.location = pos
        ball.keyframe_insert(data_path="location",frame=frame)
"#,
        )?;
        let spec = json!({"model":"motion","frames":30,"engine":"blender"});
        fs::write(
            root.join("scenes/scene-01/scene.json"),
            serde_json::to_vec(&spec)?,
        )?;
        for i in 1..=2 {
            let html = build(
                r#"<!DOCTYPE html><html><head><style>body{margin:0;background:{{bg}}}main{width:1920px;height:1080px;text-align:center;color:#1254ca;font:bold 64px sans-serif}div{padding-top:80px}</style></head><body><main data-composition-id="motion" data-start="0" data-duration="{{duration}}" data-width="1920" data-height="1080"><div>{{title}}</div></main></body></html>"#,
                &json!({"duration":i,"bg":if i==1{"transparent"}else{"white"},"title":if i==1{"Motion in depth"}else{"Motion path"}}),
            )?;
            fs::write(root.join(format!("scenes/scene-{i:02}/index.html")), html)?;
        }
        let mut log = Transcript::default();
        let run=async {
            assert!(blender(root,root,"scenes/scene-01","renders/scene-01.mp4",&spec,&mut log).await?);
            hyperframes(root,"scenes/scene-02",&root.join("renders/scene-02.mp4"),"mp4",&mut log).await?;
            ff(root,&["-f","lavfi","-i","sine=frequency=440:duration=3","voice/narration.wav"],&mut log).await?;
            fs::write(root.join("voice/timing.json"),br#"{"lines":[{"text":"Motion","words":[{"word":"Motion","start":0,"end":1}]}]}"#)?;
            assemble(root,root,2,true,&mut log).await?;
            let scene=|engine:&str|json!({"templateId":"motion","slots":{},"engine":engine,"lines":["A"]});
            let mut route:school_core::video::VideoRoute=serde_json::from_value(json!({"scenes":[scene("blender"),scene("html")]}))?;
            let warnings=qa(root,&route,&mut log).await?;
            ensure!(warnings.0.is_empty(),"{warnings:?}");
            route.scenes[1].engine=Some("blender".into());
            ensure!(qa(root,&route,&mut log).await?.0.iter().any(|s|s.starts_with("E2:")),"QA did not reject excess 3D");
            assert!(!blender(&project,root,"scenes/scene-01","renders/stub.mp4",&json!({"frames":30,"model":"missing-test-kit"}),&mut log).await?);
            Ok::<(),anyhow::Error>(())
        }.await;
        if run.is_err() {
            eprintln!(
                "{}\n{}",
                String::from_utf8_lossy(&log.stdout),
                String::from_utf8_lossy(&log.stderr)
            );
        }
        if std::env::var_os("KEEP_VIDEO_FIXTURE").is_some() {
            eprintln!("Fixture in {}", tmp.keep().display());
        }
        run
    }
}
