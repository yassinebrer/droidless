mod ui;
use serde_json::{Value, json};
use std::{
    env,
    io::Write,
    path::PathBuf,
    process::{Command, Stdio},
};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

const HELP: &str = "droidless demo | devices | connect PORT | avds | boot NAME [RAM_MB]
droidless -s SERIAL ready | inspect | memory | tap LABEL_OR_ID | tap-xy X Y
droidless -s SERIAL type TEXT | swipe X Y X2 Y2 | install APK | open PACKAGE | screenshot NEW_FILE.png | home | back";

fn program(name: &str) -> Command {
    let key = format!("DROIDLESS_{}", name.to_uppercase());
    if let Some(path) = env::var_os(key) {
        return Command::new(path);
    }
    if let Some(root) = env::var_os("ANDROID_HOME") {
        let folder = if name == "adb" {
            "platform-tools"
        } else {
            "emulator"
        };
        let path = PathBuf::from(root)
            .join(folder)
            .join(format!("{name}{}", env::consts::EXE_SUFFIX));
        if path.is_file() {
            return Command::new(path);
        }
    }
    Command::new(name)
}
fn output(cmd: &mut Command) -> Result<Vec<u8>> {
    let result = cmd.output()?;
    if !result.status.success() {
        return Err(format!(
            "{} {}",
            String::from_utf8_lossy(&result.stderr),
            String::from_utf8_lossy(&result.stdout)
        )
        .into());
    }
    Ok(result.stdout)
}
fn lines(cmd: &mut Command) -> Result<Vec<String>> {
    Ok(String::from_utf8(output(cmd)?)?
        .lines()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
        .collect())
}
fn boot_args(name: &str, ram: &str) -> Result<Vec<String>> {
    let mb = ram.parse::<u32>()?;
    if !(1536..=8192).contains(&mb) {
        return Err("Expected RAM from 1536 to 8192 MB".into());
    }
    if name.is_empty()
        || name.starts_with('-')
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
    {
        return Err("Invalid AVD name".into());
    }
    Ok([
        "-avd",
        name,
        "-memory",
        ram,
        "-no-window",
        "-noaudio",
        "-no-boot-anim",
        "-no-snapshot",
        "-read-only",
    ]
    .map(String::from)
    .to_vec())
}
fn memory(s: &str) -> Result<Value> {
    let field = |k: &str| {
        s.lines().find_map(|l| {
            l.strip_prefix(k)?
                .split_whitespace()
                .next()?
                .parse::<u64>()
                .ok()
        })
    };
    let total = field("MemTotal:").ok_or("No MemTotal")?;
    let available = field("MemAvailable:");
    Ok(
        json!({"scope":"android_guest","total_kib":total,"available_kib":available,"used_kib":available.and_then(|a|total.checked_sub(a))}),
    )
}
fn package(s: &str) -> bool {
    s.contains('.')
        && s.split('.').all(|part| {
            part.starts_with(|c: char| c.is_ascii_alphabetic())
                && part.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        })
}
fn device(serial: &str, args: &[&str]) -> Result<Value> {
    let adb = || {
        let mut cmd = program("adb");
        cmd.args(["-s", serial]);
        cmd
    };
    let shell = |args: &[&str]| -> Result<String> {
        Ok(String::from_utf8(output(adb().arg("shell").args(args))?)?)
    };
    // Non-interactive ADB shells may have no /dev/tty. Keep each dump private
    // to this invocation and remove it on normal exit and interruption.
    let inspect = || -> Result<Value> {
        let script = r#"d=$(mktemp -d /data/local/tmp/droidless.XXXXXXXX) || exit 1
trap 'rm -f "$d/ui.xml"; rmdir "$d"' EXIT
trap 'exit 1' HUP INT TERM
uiautomator dump "$d/ui.xml" >/dev/null && cat "$d/ui.xml""#;
        let raw = shell(&[script])?;
        ui::inspect(&raw)
    };
    let tap = |x: u32, y: u32| -> Result<Value> {
        let response = shell(&["input", "tap", &x.to_string(), &y.to_string()])?;
        if !response.trim().is_empty() {
            return Err(response.into());
        }
        Ok(json!({"sent":[x,y]}))
    };
    match args {
        ["ready"] => Ok(json!({"ready":shell(&["getprop","sys.boot_completed"])?.trim()=="1"})),
        ["type", text]
            if !text.is_empty()
                && text
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b" ._@-".contains(&b)) =>
        {
            let response = shell(&["input", "text", &text.replace(' ', "%s")])?;
            if !response.trim().is_empty() {
                return Err(response.into());
            }
            Ok(json!({"sent":true}))
        }
        ["swipe", a, b, c, d] => {
            let points = [a, b, c, d]
                .map(|s| s.parse::<u32>())
                .into_iter()
                .collect::<std::result::Result<Vec<_>, _>>()?;
            let p: Vec<_> = points.iter().map(u32::to_string).collect();
            let response = shell(&["input", "swipe", &p[0], &p[1], &p[2], &p[3]])?;
            if !response.trim().is_empty() {
                return Err(response.into());
            }
            Ok(json!({"sent":points}))
        }
        ["inspect"] => inspect(),
        ["memory"] => memory(&shell(&["cat", "/proc/meminfo"])?),
        ["tap", key] => {
            let (x, y) = ui::target(&inspect()?, key)?;
            tap(x, y)
        }
        ["tap-xy", x, y] => tap(x.parse()?, y.parse()?),
        ["back"] | ["home"] => {
            Ok(json!({"output":shell(&["input","keyevent",if args[0]=="home"{"3"}else{"4"}])?}))
        }
        ["open", id] if package(id) => {
            let response = shell(&[
                "monkey",
                "-p",
                id,
                "-c",
                "android.intent.category.LAUNCHER",
                "1",
            ])?;
            if !response.contains("Events injected: 1") {
                return Err(response.into());
            }
            Ok(json!({"launch_requested":id}))
        }
        ["install", path] => {
            let file = std::fs::canonicalize(path)?;
            if !file.is_file() || file.extension().and_then(|s| s.to_str()) != Some("apk") {
                return Err("Expected a local .apk".into());
            }
            let log = lines(adb().arg("install").arg(file))?;
            if !log.iter().any(|s| s == "Success") {
                return Err(log.join(" ").into());
            }
            Ok(json!({"installed":true}))
        }
        ["screenshot", path] => {
            let png = output(adb().args(["exec-out", "screencap", "-p"]))?;
            if !png.starts_with(b"\x89PNG\r\n\x1a\n") {
                return Err("Expected PNG data".into());
            }
            std::fs::File::create_new(path)?.write_all(&png)?;
            Ok(json!({"saved":path}))
        }
        _ => Err(HELP.into()),
    }
}
fn run(args: &[&str]) -> Result<Value> {
    match args {
        [] | ["--help"] => Ok(json!({"usage":HELP})),
        ["demo"] => ui::inspect(include_str!("../demo.xml")),
        ["connect", port] => {
            let port = port.parse::<std::num::NonZeroU16>()?;
            let addr = format!("127.0.0.1:{port}");
            let log = lines(program("adb").args(["connect", &addr]))?;
            if !log
                .iter()
                .any(|s| s.starts_with("connected to ") || s.starts_with("already connected to "))
            {
                return Err(log.join(" ").into());
            }
            Ok(json!({"serial":addr}))
        }
        ["devices"] => {
            let rows = lines(program("adb").arg("devices"))?;
            let devices: Vec<_> = rows
                .iter()
                .filter_map(|s| s.split_once('\t'))
                .map(|(serial, state)| json!({"serial":serial,"state":state}))
                .collect();
            Ok(json!({"devices":devices}))
        }
        ["avds"] => Ok(json!({"avds":lines(program("emulator").arg("-list-avds"))?})),
        ["boot", name] | ["boot", name, _] => {
            let ram = args.get(2).copied().unwrap_or("1536");
            let flags = boot_args(name, ram)?;
            let (stdout, stderr) = if let Some(path) = env::var_os("DROIDLESS_BOOT_LOG") {
                let file = std::fs::File::create_new(path)?;
                (Stdio::from(file.try_clone()?), Stdio::from(file))
            } else {
                (Stdio::null(), Stdio::null())
            };
            let mut child = program("emulator")
                .args(flags)
                .stdin(Stdio::null())
                .stdout(stdout)
                .stderr(stderr)
                .spawn()?;
            std::thread::sleep(std::time::Duration::from_millis(750));
            if let Some(status) = child.try_wait()? {
                return Err(format!("Emulator exited during startup ({status}). Set DROIDLESS_BOOT_LOG to a new file path for diagnostics.").into());
            }
            Ok(json!({"spawned_pid":child.id(),"requested_mb":ram,"ready":false}))
        }
        ["-s", serial, cmd @ ..] if !serial.is_empty() => device(serial, cmd),
        _ => Err(HELP.into()),
    }
}
fn main() {
    let args: Vec<_> = env::args().skip(1).collect();
    match run(&args.iter().map(String::as_str).collect::<Vec<_>>()) {
        Ok(value) => println!("{value}"),
        Err(e) => {
            eprintln!("{}", json!({"error":e.to_string()}));
            std::process::exit(1)
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn low_memory() {
        assert!(boot_args("test", "512").is_err());
        assert!(boot_args("-wipe-data", "2048").is_err());
        let flags = boot_args("phone", "1536").unwrap();
        for flag in ["-read-only", "-no-window", "-noaudio"] {
            assert!(flags.iter().any(|f| f == flag))
        }
    }
    #[test]
    fn accounting() {
        let v = memory("MemTotal: 2000 kB\nMemAvailable: 321 kB").unwrap();
        assert_eq!(v["used_kib"], 1679);
        assert!(memory("MemTotal: 1 kB").unwrap()["used_kib"].is_null());
    }
    #[test]
    fn input_validation() {
        assert!(package("com.example.app"));
        assert!(!package("com.example;echo hi"));
        assert!(run(&["tap", "OK"]).is_err());
        assert!(run(&["-s", "test", "tap-xy", "x", "1"]).is_err());
    }
}
