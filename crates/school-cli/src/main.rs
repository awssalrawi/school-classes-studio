use std::{env, fs, io, path::Path};

const LABEL: &str = "com.school-studio.server";

fn xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn plist(root: &Path, server: &Path, path: &str) -> String {
    let root = xml(&root.to_string_lossy());
    let executable = xml(&server.to_string_lossy());
    let path = xml(path);
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key><string>{LABEL}</string>
  <key>ProgramArguments</key><array><string>{executable}</string></array>
  <key>WorkingDirectory</key><string>{root}</string>
  <key>RunAtLoad</key><true/>
  <key>KeepAlive</key><true/>
  <key>ThrottleInterval</key><integer>15</integer>
  <key>EnvironmentVariables</key><dict><key>PATH</key><string>{path}</string></dict>
  <key>StandardOutPath</key><string>{root}/data/work/server.log</string>
  <key>StandardErrorPath</key><string>{root}/data/work/server-error.log</string>
</dict>
</plist>
"#
    )
}

fn setup(home: &Path, root: &Path, server: &Path) -> io::Result<()> {
    if !root.join("crates/school-server/Cargo.toml").is_file() {
        return Err(io::Error::other(
            "Run school setup-launchd from the Studio repository root",
        ));
    }
    let agents = home.join("Library/LaunchAgents");
    fs::create_dir_all(&agents)?;
    fs::create_dir_all(root.join("data/work"))?;
    let file = agents.join(format!("{LABEL}.plist"));
    let path = env::var("PATH").map_err(io::Error::other)?;
    fs::write(&file, plist(root, server, &path))?;
    println!("Wrote {}", file.display());
    println!(
        "Optional daily wake command (run separately)\nsudo pmset repeat wakeorpoweron MTWRFSU 22:55:00"
    );
    Ok(())
}

fn main() -> io::Result<()> {
    match env::args().nth(1).as_deref() {
        Some("render-page") => {
            let args: Vec<_> = env::args_os().skip(2).collect();
            let [input, output] = args.as_slice() else {
                return Err(io::Error::other(
                    "Usage: school render-page <page.json> <out.html>",
                ));
            };
            let page: school_core::pages::Page = serde_json::from_slice(&fs::read(input)?)?;
            let meta = serde_json::json!({"subject":"School Classes Studio","grade":"","branch":"","chapter":"","part":"","pages":"","book_title":"","page_id":page.title});
            let html = school_core::render::render_page(&env::current_dir()?, &page, &meta)?;
            fs::write(output, html)
        }
        Some("setup-launchd") => {
            let home = env::var_os("HOME").ok_or_else(|| io::Error::other("Missing HOME"))?;
            setup(
                Path::new(&home),
                &env::current_dir()?,
                &env::current_exe()?.with_file_name("school-server"),
            )
        }
        Some("--help" | "-h") | None => {
            println!(
                "School Classes Studio CLI {}\nUsage: school setup-launchd\n       school render-page <page.json> <out.html>",
                env!("CARGO_PKG_VERSION")
            );
            Ok(())
        }
        _ => Err(io::Error::other(
            "Expected school setup-launchd or school render-page",
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn agent_uses_absolute_paths_and_keeps_server_alive() {
        let doc = plist(
            Path::new("/a & b"),
            Path::new("/a & b/bin/school-server"),
            "/opt/homebrew/bin:/usr/bin",
        );
        assert!(doc.contains("<string>/a &amp; b/bin/school-server</string>"));
        assert!(doc.contains("<key>WorkingDirectory</key><string>/a &amp; b</string>"));
        assert!(doc.contains("<key>KeepAlive</key><true/>"));
        assert!(!doc.contains("pmset"));
    }
}
