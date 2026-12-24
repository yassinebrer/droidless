# BlueStacks behavior map

Scope: reproduce the device lifecycle and app interaction loop for agents on a development machine. Based on [Replica](https://github.com/Jakeschincariol/replica-skill)'s clean-room method. No proprietary code, assets, disk images or user content are part of this project.

## Evidence

* BlueStacks 4.240.20.1016 on Windows exposes an instance manager, player, APK handler and bundled ADB 1.0.36. Local configuration indicated a 4096 MB guest and a loopback port mapping. The player was offline. Device enumeration returned an empty list. This is configuration evidence only.
* [BlueStacks 4 ADB documentation](https://support.bluestacks.com/hc/en-us/articles/360061342631-How-to-transfer-your-apps-from-BlueStacks-4-to-BlueStacks-5) describes Android debugging access. [Instance manager documentation](https://support.bluestacks.com/hc/en-us/articles/360052834092-How-to-create-and-manage-instances-using-the-Multi-instance-Manager-on-BlueStacks-5) covers the newer version.
* [Android Emulator CLI](https://developer.android.com/studio/run/emulator-commandline) and [ADB](https://developer.android.com/tools/adb) provide the replacement interfaces.

## Design

An AVD name identifies a boot template. An ADB serial identifies a running phone. A UI snapshot is ephemeral. Resolve each selector against a fresh hierarchy before sending an input. A sent input does not imply a successful workflow. Inspect again to verify the result.

The Rust process exits between calls. The emulator and ADB server have independent lifetimes. The SDK backend requests read-only, windowless sessions with audio and snapshot loading disabled. Existing BlueStacks sessions use only ADB and retain their normal memory settings. No assumptions about BlueStacks internals are needed.

## Benchmark protocol

Compare like-for-like Android versions, resolution, APK, CPU count and host. After boot, allow 60 seconds to settle. Record guest memory and host private working set for the entire emulator process tree separately. Repeat after launching the same app and after five minutes idle. Repeat three cold boots and report medians, time to readiness and failed actions. Guest configuration, executable size and host memory are different quantities.
