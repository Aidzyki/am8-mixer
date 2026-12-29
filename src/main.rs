use eframe::egui;
use std::path::PathBuf;
use std::process::Command;
use std::sync::mpsc;
use std::time::Duration;

mod icons;
mod mixer;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Tab {
    All,
    Apps,
    Outputs,
    Mics,
}

#[derive(Clone)]
struct AudioDevice {
    id: u32,
    name: String,
    desc: String,
    volume: u32,
    muted: bool,
    is_default: bool,
}

#[derive(Clone)]
struct AppStream {
    id: u32,
    sink_id: u32,
    icon: String,
    name: String,
    volume: u32,
    muted: bool,
}

fn pactl_out(args: &[&str]) -> String {
    Command::new("pactl")
        .env("LC_ALL", "C")
        .args(args)
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default()
}

type Snapshot = (Vec<AudioDevice>, Vec<AudioDevice>, Vec<AppStream>);
type AudioTx = mpsc::Sender<Vec<String>>;

fn audio_worker(ctx: egui::Context) -> (AudioTx, mpsc::Receiver<Snapshot>) {
    let (tx, rx) = mpsc::channel::<Vec<String>>();
    let (publish, updates) = mpsc::channel();
    let connected = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let online = connected.clone();
    let refresh = tx.clone();
    std::thread::spawn(move || {
        use std::{
            io::{BufRead, BufReader},
            os::unix::net::UnixStream,
            sync::atomic::Ordering,
        };
        let Some(dir) = std::env::var_os("XDG_RUNTIME_DIR") else {
            return;
        };
        let path = PathBuf::from(dir).join("streamhat/events.sock");
        loop {
            if let Ok(stream) = UnixStream::connect(&path) {
                let _ = stream.set_read_timeout(Some(Duration::from_secs(20)));
                let mut seq = None;
                for line in BufReader::new(stream).lines().map_while(Result::ok) {
                    let Ok(msg) = serde_json::from_str::<serde_json::Value>(&line) else {
                        continue;
                    };
                    online.store(true, Ordering::Relaxed);
                    let next = msg["audio_seq"].as_u64().unwrap_or_default();
                    if seq != Some(next) && refresh.send(Vec::new()).is_err() {
                        return;
                    }
                    seq = Some(next);
                }
                online.store(false, Ordering::Relaxed);
                if refresh.send(Vec::new()).is_err() {
                    return;
                }
            }
            std::thread::sleep(Duration::from_secs(3));
        }
    });
    std::thread::spawn(move || {
        let mut dirty = true;
        loop {
            let wait = if dirty {
                Duration::from_millis(45)
            } else if connected.load(std::sync::atomic::Ordering::Relaxed) {
                Duration::from_secs(12)
            } else {
                Duration::from_millis(1200)
            };
            match rx.recv_timeout(wait) {
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    let (sink, src) = parse_defaults();
                    let snapshot = (
                        parse_devices("sinks", "Sink #", &sink, false),
                        parse_devices("sources", "Source #", &src, true),
                        parse_apps(),
                    );
                    if publish.send(snapshot).is_err() {
                        break;
                    }
                    ctx.request_repaint();
                    dirty = false;
                }
                Ok(first) => {
                    let mut batch = vec![first];
                    if batch[0].first().is_some_and(|s| s.ends_with("-volume")) {
                        std::thread::sleep(Duration::from_millis(16));
                    }
                    for cmd in rx.try_iter() {
                        if cmd.len() == 3
                            && cmd[0].ends_with("-volume")
                            && batch
                                .last()
                                .is_some_and(|prev| prev.get(..2) == cmd.get(..2))
                        {
                            *batch.last_mut().unwrap() = cmd;
                        } else {
                            batch.push(cmd);
                        }
                    }
                    for cmd in batch.into_iter().filter(|cmd| !cmd.is_empty()) {
                        let _ = Command::new("pactl").env("LC_ALL", "C").args(cmd).status();
                    }
                    dirty = true;
                }
            }
        }
    });
    (tx, updates)
}

fn parse_percent(line: &str) -> Option<u32> {
    let pct_pos = line.find('%')?;
    let before = &line[..pct_pos];
    let digits: String = before
        .chars()
        .rev()
        .take_while(|c| c.is_ascii_digit())
        .collect::<String>()
        .chars()
        .rev()
        .collect();
    digits.parse::<u32>().ok().map(|v| v.min(150))
}

fn parse_defaults() -> (String, String) {
    let out = pactl_out(&["info"]);
    let mut def_sink = String::new();
    let mut def_src = String::new();
    for line in out.lines() {
        if let Some(v) = line.strip_prefix("Default Sink:") {
            def_sink = v.trim().to_string();
        } else if let Some(v) = line.strip_prefix("Default Source:") {
            def_src = v.trim().to_string();
        }
    }
    (def_sink, def_src)
}

fn parse_devices(
    kind: &str,
    header_prefix: &str,
    default_name: &str,
    skip_monitors: bool,
) -> Vec<AudioDevice> {
    let out = pactl_out(&["list", kind]);
    let mut items = Vec::new();
    let mut cur: Option<AudioDevice> = None;

    for raw in out.lines() {
        let line = raw.trim();
        if let Some(rest) = line.strip_prefix(header_prefix) {
            if let Some(d) = cur.take() {
                if !skip_monitors || !d.name.ends_with(".monitor") {
                    items.push(d);
                }
            }
            let id = rest.trim().parse::<u32>().unwrap_or(0);
            cur = Some(AudioDevice {
                id,
                name: String::new(),
                desc: String::new(),
                volume: 100,
                muted: false,
                is_default: false,
            });
        } else if let Some(d) = cur.as_mut() {
            if let Some(v) = line.strip_prefix("Name:") {
                d.name = v.trim().to_string();
                d.is_default = d.name == default_name;
            } else if let Some(v) = line.strip_prefix("Description:") {
                d.desc = v.trim().to_string();
            } else if let Some(v) = line.strip_prefix("Mute:") {
                d.muted = v.trim() == "yes";
            } else if line.starts_with("Volume:") {
                if let Some(p) = parse_percent(line) {
                    d.volume = p;
                }
            }
        }
    }
    if let Some(d) = cur {
        if !skip_monitors || !d.name.ends_with(".monitor") {
            items.push(d);
        }
    }
    for d in &mut items {
        if d.desc.is_empty() {
            d.desc = d.name.clone();
        }
    }
    items
}

fn parse_apps() -> Vec<AppStream> {
    let out = pactl_out(&["list", "sink-inputs"]);
    let mut items = Vec::new();
    let mut cur: Option<(AppStream, String)> = None;

    for raw in out.lines() {
        let line = raw.trim();
        if let Some(rest) = line.strip_prefix("Sink Input #") {
            if let Some((mut app, media)) = cur.take() {
                if app.name.is_empty() {
                    app.name = if media.is_empty() {
                        format!("App #{}", app.id)
                    } else {
                        media
                    };
                }
                items.push(app);
            }
            let id = rest.trim().parse::<u32>().unwrap_or(0);
            cur = Some((
                AppStream {
                    id,
                    sink_id: 0,
                    icon: String::new(),
                    name: String::new(),
                    volume: 100,
                    muted: false,
                },
                String::new(),
            ));
        } else if let Some((app, media)) = cur.as_mut() {
            if let Some(v) = line.strip_prefix("Sink:") {
                app.sink_id = v.trim().parse::<u32>().unwrap_or(0);
            } else if let Some(v) = line.strip_prefix("Mute:") {
                app.muted = v.trim() == "yes";
            } else if line.starts_with("Volume:") {
                if let Some(p) = parse_percent(line) {
                    app.volume = p;
                }
            } else if let Some(v) = line.strip_prefix("application.icon_name = ") {
                app.icon = v.trim().trim_matches('"').to_owned();
            } else if let Some(v) = line.strip_prefix("application.name = ") {
                app.name = v.trim().trim_matches(char::from(34)).to_string();
            } else if let Some(v) = line.strip_prefix("media.name = ") {
                *media = v.trim().trim_matches(char::from(34)).to_string();
            }
        }
    }
    if let Some((mut app, media)) = cur {
        if app.name.is_empty() {
            app.name = if media.is_empty() {
                format!("App #{}", app.id)
            } else {
                media
            };
        }
        items.push(app);
    }
    items
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("am8-mixer")
            .with_inner_size([460.0, 500.0])
            .with_min_inner_size([420.0, 420.0]),
        ..Default::default()
    };
    eframe::run_native(
        "am8-mixer",
        options,
        Box::new(|cc| Ok(Box::new(mixer::MixerApp::new(cc)))),
    )
}
