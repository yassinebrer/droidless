# Droidless VM · experimental

A one-vCPU, x86-64 virtual machine monitor written in Rust. Linux KVM executes guest instructions. The monitor supplies the Linux boot parameters, a flat protected-mode CPU state, anonymous guest memory, timers, interrupt routing and a serial output device. No QEMU process, Android SDK Emulator, AVD, ADB server or BlueStacks instance runs in this path.

This is a batch runtime for trusted programs. The small guest init runs one workload, emits checkpoints over the UART and exits. There is no display, application launcher, persistent storage, network, package manager, Play Services or Android framework service layer. The main Droidless CLI still needs its original backend for interactive phone controls.

## Host requirements

Use a disposable x86-64 Linux machine with KVM access, stable Rust, Python 3, static BusyBox, cpio, gzip, curl, tar, unzip, e2fsprogs and binutils. The tested host was an Ubuntu GitHub runner. Native Windows is unsupported. Do not run the VM as root. The Android userspace is old. Only use trusted inputs on an isolated host. Neither the VM nor its serial protocol is hardened for hostile guests.

## Boot a minimal Linux guest

From the vm directory, with a readable x86-64 bzImage that includes a serial console, initrd and gzip support:

```bash
cargo test --locked
cargo build --release --locked
bash make-initrd.sh
cp /path/to/bzImage images/kernel
timeout 45 target/release/droidless-vm images/kernel images/initrd.gz 256 pci=off
python3 bench.py images/kernel images/initrd.gz 256 --phase linux --out images/linux.json
```

The monitor reads a bootable kernel and a compressed initramfs. Use the supplied init or finish your own init with a line containing DROIDLESS:done on ttyS0. Guest console output goes to stdout. The monitor emits JSON checkpoints to stderr.

## Prepare an Android Runtime guest

Supply the [Android 7.1.1 x86-64 API 25 revision 1 archive](https://dl.google.com/android/repository/sys-img/android/x86_64-25_r01.zip) under the applicable terms. The builder verifies its hash, extracts Android userspace with debugfs, adds static Alpine BusyBox and builds a small Rust compatibility library. It does not package Google system files into a release. Allow 4 GiB of temporary disk space. Rebuilding replaces the previous initramfs.

For the included benchmark, install a JDK and set ANDROID_HOME to a directory containing Android build-tools with D8. D8 only converts the example Java class to DEX at build time. With an existing API 25-compatible DEX file, neither build-tools nor ANDROID_HOME is needed.

```bash
bash android-image.sh /path/to/x86_64-25_r01.zip
python3 bench.py images/kernel images/initrd.gz 384
```

To supply your own trusted headless class with a public static void main(String[] args) method:

```bash
bash android-image.sh /path/to/x86_64-25_r01.zip /path/to/classes.dex org.example.Main
timeout 60 target/release/droidless-vm images/kernel images/initrd.gz 384
```

You can reuse an existing Android initramfs for another main class. The Rust loader appends a temporary archive in guest memory. Nothing writes to your base image.

```bash
timeout 60 target/release/droidless-vm images/kernel images/initrd.gz 384 --dex /path/to/hello.dex Hello
```

The ART launcher uses interpreter mode with a 64 MiB Java heap limit. The included probe checks the VM identity and sorts 262,144 integers. The benchmark records a checkpoint before the Java process exits. It exercises no graphics, Android activities or app services. The compatibility library implements the private shared-memory allocation used by this ART build via Linux memfd. Other ashmem operations are outside its scope.

## What the benchmark counts

Each run starts a new monitor process. Linux smaps_rollup supplies resident set size (RSS) and proportional set size (PSS) of that process, including resident guest pages. VmHWM is the process RSS high-water mark. Guest pages are allocated on demand. The configured RAM limit is a maximum guest address space, not the measured host footprint.

These figures exclude host kernel allocations for KVM, disk cache outside the process, build tools and the cost of compiling the workload. The VM has no separate userspace emulator process. Median elapsed time includes loading the kernel and guest image. Repeated starts may benefit from warm host caches.

