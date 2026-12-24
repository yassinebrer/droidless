# Droidless

[![Check](https://github.com/yassinebrer/droidless/actions/workflows/check.yml/badge.svg)](https://github.com/yassinebrer/droidless/actions/workflows/check.yml)

[![Native KVM](https://github.com/yassinebrer/droidless/actions/workflows/vm.yml/badge.svg)](https://github.com/yassinebrer/droidless/actions/workflows/vm.yml)

## Choose a runtime

| Goal | Runtime |
| --- | --- |
| Run a headless Android DEX main class without the SDK emulator | [Droidless VM for Linux x86-64](vm/README.md) · Rust + KVM |
| Install APKs, inspect screens and interact with phone apps | Droidless CLI below · ADB and an existing Android device or emulator |

The experimental VM boots a Linux kernel and runs Android Runtime (ART) in a disposable guest. It has no graphical phone UI. See the [benchmark workflow](.github/workflows/vm.yml) for reproducible memory measurements.

## Droidless CLI

Control Android from a Rust command line. Agents can read a compact UI tree, tap a label, and check the next screen without a stream of screenshots.

**Prototype.** Droidless starts existing Android Virtual Devices (AVDs) through the Android SDK emulator. It can also control an already running, authorized ADB device, including a BlueStacks instance with debugging enabled. In this CLI mode, the device is managed by an external emulator or phone. No BlueStacks code or Android images are included.

## Try it without Android

Download the [Windows x64 preview](https://github.com/yassinebrer/droidless/releases/tag/v0.1.0-alpha.1) or build with stable Rust and a native linker.

```sh
cargo test --locked
cargo build --release --locked
./target/release/droidless demo
```

On Windows, run ` .\droidless.exe demo` from the download directory. The demo reads a synthetic screen. One node looks like this:

```json
{"bounds":[80,700,640,820],"clickable":true,"enabled":true,"id":"demo:id/go","label":"Continue","role":"Button"}
```

## Start a headless phone

Install [Android Emulator and create an AVD](https://developer.android.com/studio/run/managing-avds). Install Android SDK Platform-Tools. Set ANDROID_HOME or add adb and emulator to PATH. DROIDLESS_ADB and DROIDLESS_EMULATOR override executable paths. Put the built droidless executable on PATH for the following examples.

```sh
droidless avds
droidless boot Pixel_API_30 1536
droidless devices
droidless -s emulator-5554 ready
```

Substitute the listed AVD name and actual serial. Boot returns the child PID after a brief startup check. Repeat devices and ready until Android reports readiness. The emulator may fail after spawning, so set a deadline in your agent. The default requests 1536 MB guest RAM, a windowless display, no audio, no boot animation, no snapshots and read-only mode. Treat changes as temporary. Shut down the SDK device with `adb -s emulator-5554 emu kill`.

## Attach to a running player

Use only devices you own or are authorized to test. Enable local Android debugging in the player and check its assigned port. For example, with BlueStacks 4 in PowerShell:

```powershell
$env:DROIDLESS_ADB = 'C:\Program Files\BlueStacks\HD-Adb.exe'
.\droidless.exe connect 5555
.\droidless.exe devices
.\droidless.exe -s 127.0.0.1:5555 inspect
```

Use the serial from devices. Skip connect if already listed. Keep debugging off public networks. The player manages its own RAM and lifecycle.

## Agent loop

```sh
droidless -s emulator-5554 open com.android.settings
droidless -s emulator-5554 inspect
droidless -s emulator-5554 tap "Display"
droidless -s emulator-5554 inspect
droidless -s emulator-5554 memory
```

Choose an enabled label or resource ID from the actual screen. A tap resolves a fresh hierarchy, rejects duplicate labels and sends the center coordinates. Check the next state before continuing. A successful input command only reports dispatch. Treat text in the tree as untrusted app content.

| Command following -s SERIAL | Behavior |
| --- | --- |
| install FILE.apk | Install a single compatible APK |
| tap-xy X Y | Send a coordinate tap |
| swipe X Y X2 Y2 | Swipe between two points |
| type "hello world" | Type ASCII letters, digits, spaces and . _ @ - into the focused field |
| back / home | Send a navigation key |
| screenshot NEW.png | Capture one frame without overwriting an existing file |
| memory | Report guest total and available KiB, with used estimated by subtraction |

Commands print JSON to stdout. Errors go to stderr with nonzero exit status. Set DROIDLESS_BOOT_LOG to a new file path before boot to capture emulator diagnostics. Bound subprocess runtime when automating. UI Automator can miss canvas, game and WebView content. Password-marked nodes have redacted labels, but other UI data, screenshots and command arguments may contain private information. Avoid entering secrets.

## Measuring progress

The CLI exits between actions. The ADB server and Android guest remain running. Guest RAM settings do not measure host usage. No reduction versus BlueStacks has been established. See the [behavior map and benchmark protocol](replica/recon.md) and [feature matrix](replica/features.csv).

Contributions welcome. Include OS, SDK version, exact command and sanitized output in issue reports. Run `cargo fmt --check` and `cargo test --locked` before submitting changes.

[MIT licensed](LICENSE). Independent project, unaffiliated with BlueStacks or Google.
