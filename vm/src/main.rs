mod boot;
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
fn main() -> Result<()> {
    let started = Instant::now();
    let args: Vec<_> = env::args().skip(1).collect();
    if args.len() < 3 {
        return Err("usage: droidless-vm KERNEL INITRD RAM_MIB [CMDLINE]".into());
    }
    let mb = args[2].parse::<usize>()?;
    if !(128..=2048).contains(&mb) {
        return Err("RAM must be 128..2048 MiB".into());
    }
    let cmd = format!(
        "console=ttyS0,115200 earlyprintk=serial,ttyS0,115200 reboot=k panic=1 nokaslr noapic acpi=off i8042.noaux i8042.nokbd tsc=reliable random.trust_cpu=on {}",
        args[3..].join(" ")
    );
    let mut mem = vec![0u8; mb << 20];
    boot::load(&mut mem, &args[0], &args[1], &cmd)?;
    let kvm = Kvm::new()?;
    let vm = kvm.create_vm()?;
    vm.set_tss_address(0xfffbd000)?;
    vm.set_identity_map_address(0xfffbc000)?;
    vm.create_irq_chip()?;
    vm.create_pit2(kvm_pit_config::default())?;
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
        vm.set_user_memory_region(region)?;
    }
    let mut vcpu = vm.create_vcpu(0)?;
    let mut cpuid = kvm.get_supported_cpuid(KVM_MAX_CPUID_ENTRIES)?;
    for leaf in cpuid.as_mut_slice() {
        if leaf.function == 1 {
            leaf.ecx |= 1 << 31;
            leaf.ebx = (leaf.ebx & 0xffff) | (1 << 16);
        }
    }
    vcpu.set_cpuid2(&cpuid)?;
    let mut s = vcpu.get_sregs()?;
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
    vcpu.set_sregs(&s)?;
    vcpu.set_regs(&kvm_regs {
        rip: boot::START as u64,
        rsi: boot::PARAMS as u64,
        rflags: 2,
        rsp: 0x9000,
        ..Default::default()
    })?;
    report("start", mb, started)?;
    let mut uart = [0u8; 8];
    let mut line = Vec::new();
    let mut stdout = io::stdout().lock();
    loop {
        match vcpu.run() {
            Ok(VcpuExit::IoOut(port, bytes)) => {
                let v = bytes[0];
                match port {
                    0x3f8 if uart[3] & 128 == 0 => {
                        if v != 13 && line.len() < 8192 {
                            line.push(v);
                        }
                        if v == 10 {
                            stdout.write_all(&line)?;
                            stdout.flush()?;
                            if line.starts_with(b"DROIDLESS:") {
                                report(std::str::from_utf8(&line)?.trim(), mb, started)?;
                            }
                            if line == b"DROIDLESS:done\n" {
                                break;
                            }
                            line.clear();
                        }
                    }
                    0x3f9 if uart[3] & 128 == 0 => {
                        uart[1] = v & 15;
                    }
                    0x3f8..=0x3ff => uart[(port - 0x3f8) as usize] = v,
                    0x64 if v == 0xfe => return Err("guest rebooted".into()),
                    _ => {}
                }
            }
            Ok(VcpuExit::IoIn(port, bytes)) => {
                bytes.fill(match port {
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
