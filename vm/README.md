# Droidless VM · experimental

A one-vCPU, x86-64 virtual machine monitor written in Rust. Linux KVM executes guest instructions. The monitor supplies the Linux boot parameters, a flat protected-mode CPU state, anonymous guest memory, timers, interrupt routing and a serial output device. No QEMU process, Android SDK Emulator, AVD, ADB server or BlueStacks instance runs in this path.

This is a batch runtime for trusted programs. The small guest init runs one workload, emits checkpoints over the UART and exits. There is no display, application launcher, persistent storage, network, package manager, Play Services or Android framework service layer. The main Droidless CLI still needs its original backend for interactive phone controls.

## Host requirements

Use a disposable x86-64 Linux machine with KVM access, stable Rust, Python 3, static BusyBox, cpio, gzip, unzip, e2fsprogs and binutils. The tested host was an Ubuntu GitHub runner. Native Windows is unsupported. Do not run the VM as root. The guest kernel and Android software are old. Only use trusted inputs on an isolated host. Neither the VM nor its serial protocol is hardened for hostile guests.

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

## What the benchmark counts

Each run starts a new monitor process. Linux smaps_rollup supplies resident set size (RSS) and proportional set size (PSS) of that process, including resident guest pages. VmHWM is the process RSS high-water mark. Guest pages are allocated on demand. The configured RAM limit is a maximum guest address space, not the measured host footprint.

These figures exclude host kernel allocations for KVM, disk cache outside the process, build tools and the cost of compiling the workload. The VM has no separate userspace emulator process. Median elapsed time includes loading the kernel and guest image. Repeated starts may benefit from warm host caches.

