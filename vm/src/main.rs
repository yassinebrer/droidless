mod boot;
mod payload;
use kvm_bindings::*;
use kvm_ioctls::{Kvm, VcpuExit};
use serde_json::json;
use std::{
    env, fs,
    io::{self, Write},
    time::Instant,
};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
fn report(phase: &str, mb: usize, started: Instant) -> Result<()> {
    let status = fs::read_to_string("/proc/self/status")?;
    let kb = |name: &str| {
        status.lines().find_map(|s| {
            s.strip_prefix(name)?
                .split_whitespace()
                .next()?
                .parse::<usize>()
                .ok()
        })
    };
    let rollup = fs::read_to_string("/proc/self/smaps_rollup")?;
    let metric = |name: &str| {
        rollup.lines().find_map(|s| {
            s.strip_prefix(name)?
                .split_whitespace()
                .next()?
                .parse::<usize>()
                .ok()
        })
    };
    eprintln!(
        "{}",
        json!({"phase":phase,"elapsed_ms":started.elapsed().as_millis(),"guest_limit_mib":mb,"host_rss_kib":metric("Rss:"),"host_pss_kib":metric("Pss:"),"host_peak_rss_kib":kb("VmHWM:"),"host_swap_kib":kb("VmSwap:")})
    );
    Ok(())
}
/// Restrict the entire VM process, including guest mapping and payload buffers.
/// Use decimal MB so the stricter of MB and MiB applies. Preserve tighter limits.
fn cap_address_space() -> io::Result<()> {
    let mut r = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // SAFETY: r is initialized and both calls receive a valid, aligned pointer.
    unsafe {
        if libc::getrlimit(libc::RLIMIT_AS, &mut r) != 0 {
            return Err(io::Error::last_os_error());
        }
        r.rlim_cur = r.rlim_cur.min(511_999_999);
        if libc::setrlimit(libc::RLIMIT_AS, &r) != 0 {
            return Err(io::Error::last_os_error());
        }
    }
    Ok(())
}
fn main() -> Result<()> {
    let started = Instant::now();
    let args: Vec<_> = env::args().skip(1).collect();
    if args.len() < 3 {
        return Err(
            "usage: droidless-vm KERNEL INITRD RAM_MIB [--apk FILE | --dex FILE CLASS] [CMDLINE]"
                .into(),
        );
    }
    let mb = args[2].parse::<usize>()?;
    if !(128..=2048).contains(&mb) {
        return Err("RAM must be 128..2048 MiB".into());
    }
    let (overlay, extra) = match args[3..].first().map(String::as_str) {
        Some("--apk") if args.len() == 5 => {
            if mb > 448 {
                return Err("APK mode allows at most 448 MiB guest RAM".into());
            }
            cap_address_space()?;
            (payload::apk(&args[4])?, &args[5..])
        }
        Some("--apk") => return Err("expected --apk FILE".into()),
        Some("--dex") if args.len() >= 6 => (payload::archive(&args[4], &args[5])?, &args[6..]),
        Some("--dex") => return Err("expected --dex FILE CLASS".into()),
        _ => (Vec::new(), &args[3..]),
    };
    let cmd = format!(
        "console=ttyS0,115200 earlyprintk=serial,ttyS0,115200 reboot=k panic=1 nokaslr noapic acpi=off i8042.noaux i8042.nokbd tsc=reliable random.trust_cpu=on pci=off rootfstype=ramfs cma=0 {}",
        extra.join(" ")
    );
    let mut mem = memmap2::MmapMut::map_anon(mb << 20)?;
    boot::load(&mut mem, &args[0], &args[1], &cmd, &overlay)?;
    drop(overlay);

    let kvm = Kvm::new().map_err(|e| format!("Kvm::new(): {e}"))?;
    let vm = kvm
        .create_vm()
        .map_err(|e| format!("kvm.create_vm(): {e}"))?;
    vm.set_tss_address(0xfffbd000)
        .map_err(|e| format!("vm.set_tss_address(0xfffbd000): {e}"))?;
    vm.set_identity_map_address(0xfffbc000)
        .map_err(|e| format!("vm.set_identity_map_address(0xfffbc000): {e}"))?;
    vm.create_irq_chip()
        .map_err(|e| format!("vm.create_irq_chip(): {e}"))?;
    vm.create_pit2(kvm_pit_config::default())
        .map_err(|e| format!("vm.create_pit2(kvm_pit_config::default()): {e}"))?;
    let region = kvm_userspace_memory_region {
        slot: 0,
        guest_phys_addr: 0,
        memory_size: mem.len() as u64,
        userspace_addr: mem.as_mut_ptr() as u64,
        flags: 0,
    };
    // SAFETY: mem is never resized, outlives vm and vcpu, and is only accessed
    // by this single thread while the virtual CPU is stopped.
    unsafe {
        vm.set_user_memory_region(region)
            .map_err(|e| format!("vm.set_user_memory_region(region): {e}"))?;
    }
    let mut vcpu = vm
        .create_vcpu(0)
        .map_err(|e| format!("vm.create_vcpu(0): {e}"))?;
    let mut cpuid = kvm
        .get_supported_cpuid(KVM_MAX_CPUID_ENTRIES)
        .map_err(|e| format!("kvm.get_supported_cpuid(KVM_MAX_CPUID_ENTRIES): {e}"))?;
    for leaf in cpuid.as_mut_slice() {
        if leaf.function == 1 {
            leaf.ecx |= 1 << 31;
            leaf.ebx = (leaf.ebx & 0xffff) | (1 << 16);
        }
    }
    vcpu.set_cpuid2(&cpuid)
        .map_err(|e| format!("vcpu.set_cpuid2(&cpuid): {e}"))?;
    let mut s = vcpu
        .get_sregs()
        .map_err(|e| format!("vcpu.get_sregs(): {e}"))?;
    let code = kvm_segment {
        base: 0,
        limit: u32::MAX,
        selector: 16,
        type_: 11,
        present: 1,
        db: 1,
        s: 1,
        g: 1,
        ..Default::default()
    };
    let data = kvm_segment {
        selector: 24,
        type_: 3,
        ..code
    };
    s.gdt.base = 0x500;
    s.gdt.limit = 31;
    s.cs = code;
    s.ds = data;
    s.es = data;
    s.fs = data;
    s.gs = data;
    s.ss = data;
    s.cr0 = 0x11;
    s.cr4 = 0;
    s.efer = 0;
    vcpu.set_sregs(&s)
        .map_err(|e| format!("vcpu.set_sregs(&s): {e}"))?;
    vcpu.set_regs(&kvm_regs {
        rip: boot::START as u64,
        rsi: boot::PARAMS as u64,
        rflags: 2,
        rsp: 0x9000,
        ..Default::default()
    })?;
    report("start", mb, started)?;
    let mut uart = [0u8; 8];
    let mut tx_irq = false;
    let mut line = Vec::new();
    let mut stdout = io::stdout().lock();
    loop {
        match vcpu.run() {
            Ok(VcpuExit::IoOut(port, bytes)) => {
                let v = bytes[0];
                match port {
                    0x3f8 if uart[4] & 16 != 0 => {}
                    0x3f8 if uart[3] & 128 == 0 => {
                        if uart[1] & 2 != 0 && !tx_irq {
                            tx_irq = true;
                            vm.set_irq_line(4, true)?;
                        }
                        if v != 13 && (line.len() < 8192 || v == 10) {
                            line.push(v);
                        }
                        if v == 10 {
                            stdout.write_all(&line)?;
                            stdout.flush()?;
                            if line.starts_with(b"DROIDLESS:") {
                                report(std::str::from_utf8(&line)?.trim(), mb, started)?;
                            }
                            if line == b"DROIDLESS:failed\n" {
                                return Err("Android workload failed".into());
                            }
                            if line == b"DROIDLESS:done\n" {
                                break;
                            }
                            line.clear();
                        }
                    }
                    0x3f9 if uart[3] & 128 == 0 => {
                        if (v ^ uart[1]) & 2 != 0 {
                            tx_irq = v & 2 != 0;
                            vm.set_irq_line(4, tx_irq)?;
                        }
                        uart[1] = v & 15;
                    }
                    0x3f8..=0x3ff => uart[(port - 0x3f8) as usize] = v,
                    0x64 if v == 0xfe => return Err("guest rebooted".into()),
                    _ => {}
                }
            }
            Ok(VcpuExit::IoIn(port, bytes)) => {
                bytes.fill(match port {
                    0x3fa if tx_irq => {
                        tx_irq = false;
                        vm.set_irq_line(4, false)?;
                        0xc2
                    }
                    0x3fa => 0xc1,
                    0x3fd => 0x60,
                    0x3fe => {
                        if uart[4] & 16 != 0 {
                            0x90
                        } else {
                            0xb0
                        }
                    }
                    0x3f8..=0x3ff => uart[(port - 0x3f8) as usize],
                    0x70 | 0x71 | 0x61 => 0,
                    _ => 0xff,
                });
            }
            Ok(VcpuExit::MmioRead(_, data)) => data.fill(0xff),
            Ok(VcpuExit::MmioWrite(..)) => {}
            Err(e) if e.errno() == libc::EINTR => continue,
            other => return Err(format!("unexpected VM exit: {other:?}").into()),
        }
    }
    Ok(())
}
