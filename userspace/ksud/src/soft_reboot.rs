use std::{
    ffi::CString,
    fs::{File, OpenOptions},
    io::Write,
    os::fd::{AsRawFd, OwnedFd},
    panic::AssertUnwindSafe,
    process::{Child, Command},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use anyhow::{Context, Result, bail, ensure};
use libc::_exit;
use log::{error, info, warn};
use prop_rs_android::{resetprop::ResetProp, sys_prop};
use rustix::{
    event::{PollFd, PollFlags, poll},
    fs::{MemfdFlags, Timespec, memfd_create},
    io::{Errno, FdFlags, fcntl_getfd, fcntl_setfd, read},
    pipe::{PipeFlags, pipe_with},
    process::chdir,
};

use crate::{
    assets, defs,
    init_event::{on_boot_completed, on_post_fs_data, on_services, run_stage},
    ksucalls,
    module::ScriptWait,
    utils::{self, switch_mnt_ns},
};

const WAITSYS_FD_ENV: &str = "KSU_WAITSYS_FD";
const SOFT_REBOOT_LOG: &str = "/data/adb/ksu/log/soft-reboot.log";
const DEFAULT_PATH: &str = "/system/bin:/system/xbin:/vendor/bin:/odm/bin:/product/bin:/apex/com.android.runtime/bin:/data/adb/ksu/bin";

/// Upper bound for waiting on `sys.boot_completed` after services were started.
const BOOT_COMPLETED_TIMEOUT: Duration = Duration::from_secs(180);
/// Upper bound for waiting on init services to report stopped after `stop`.
const SERVICE_STOP_TIMEOUT: Duration = Duration::from_secs(10);
/// If post-fs-data is still not done after this, start the Android services anyway
/// so the device never stays frozen with SurfaceFlinger/zygote stopped.
const POST_FS_DATA_WATCHDOG: Duration = Duration::from_secs(60);
/// Upper bound for one `/system/bin/stop` or `/system/bin/start` invocation.
const SERVICE_COMMAND_TIMEOUT: Duration = Duration::from_secs(12);
/// Services stopped/started by AOSP's /system/bin/stop and start.
const DEFAULT_SERVICES: [&str; 4] = ["netd", "surfaceflinger", "audioserver", "zygote"];

struct Waitsys {
    child: Child,
    read_fd: OwnedFd,
}

impl Waitsys {
    fn spawn() -> Result<Self> {
        let waitsys = assets::get_asset_data("waitsys").context("waitsys is not embedded")?;
        let executable_fd = memfd_create("waitsys", MemfdFlags::CLOEXEC)
            .context("failed to create waitsys memfd")?;
        let mut executable = File::from(executable_fd);
        executable
            .write_all(&waitsys)
            .context("failed to write waitsys to memfd")?;

        let (read_fd, write_fd) =
            pipe_with(PipeFlags::CLOEXEC).context("failed to create waitsys pipe")?;
        fcntl_setfd(
            &write_fd,
            fcntl_getfd(&write_fd).context("get write_fd flags")? & !FdFlags::CLOEXEC,
        )
        .context("set write_fd flags")?;

        let mut cmd = Command::new(format!("/proc/self/fd/{}", executable.as_raw_fd()));
        cmd.env(WAITSYS_FD_ENV, format!("{}", write_fd.as_raw_fd()));
        let child = cmd.spawn()?;

        drop(write_fd);
        drop(executable);
        Ok(Self { child, read_fd })
    }

    fn wait_for_signal(&self, expected: u8, timeout: Duration) -> Result<()> {
        let deadline = Instant::now() + timeout;
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                bail!("timed out waiting for signal {expected}");
            }
            let remaining = Timespec::try_from(remaining)?;
            let mut poll_fd = [PollFd::new(&self.read_fd, PollFlags::IN)];
            let ready = match poll(&mut poll_fd, Some(&remaining)) {
                Err(Errno::INTR) => continue,
                result => result,
            }?;
            if ready == 0 {
                bail!("timed out waiting for signal {expected}");
            }

            let mut signal = [0_u8; 1];
            let bytes_read = match read(&self.read_fd, &mut signal) {
                Err(Errno::INTR) => continue,
                result => result,
            }?;
            ensure!(
                bytes_read == 1,
                "waitsys pipe closed before signal {expected}"
            );
            let signal = signal[0];
            ensure!(
                signal == expected,
                "unexpected waitsys signal {signal}, expected {expected}"
            );
            return Ok(());
        }
    }

    fn terminate(&mut self) -> Result<()> {
        self.child.kill().ok();
        self.child.wait().context("wait for waitsys")?;
        Ok(())
    }
}

impl Drop for Waitsys {
    fn drop(&mut self) {
        if let Err(error) = self.terminate() {
            warn!("failed to clean up waitsys: {error:#}");
        }
    }
}

fn terminate_waitsys(waitsys: &mut Option<Waitsys>) {
    if let Some(mut waitsys) = waitsys.take()
        && let Err(error) = waitsys.terminate()
    {
        warn!("failed to clean up waitsys: {error:#}");
    }
}

fn append_soft_reboot_log(message: &str) {
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    if let Some(parent) = std::path::Path::new(SOFT_REBOOT_LOG).parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(mut file) = OpenOptions::new()
        .create(true)
        .append(true)
        .open(SOFT_REBOOT_LOG)
    {
        let _ = writeln!(file, "[{timestamp}] {message}");
    }
}

fn step(message: &str) {
    info!("{message}");
    append_soft_reboot_log(message);
}

fn install_panic_logger() {
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        append_soft_reboot_log(&format!("panic: {info}"));
        default_hook(info);
    }));
}

const fn resetprop() -> ResetProp {
    ResetProp {
        skip_svc: true,
        persistent: false,
        persist_only: false,
        verbose: false,
        show_context: false,
        rebuild: false,
    }
}

const fn resetprop_persistent() -> ResetProp {
    ResetProp {
        skip_svc: true,
        persistent: true,
        persist_only: false,
        verbose: false,
        show_context: false,
        rebuild: false,
    }
}

const fn resetprop_service() -> ResetProp {
    ResetProp {
        skip_svc: false,
        persistent: false,
        persist_only: false,
        verbose: false,
        show_context: false,
        rebuild: false,
    }
}

/// Set a property directly (mmap), falling back to property_service, and verify the value.
fn set_prop_verified(rp: &ResetProp, name: &str, value: &str) -> bool {
    match rp.set(name, value) {
        Ok(_) if sys_prop::get(name).as_deref() == Some(value) => return true,
        Ok(_) => warn!("{name} is not {value} after direct write"),
        Err(e) => warn!("failed to set {name}={value} directly: {e}"),
    }
    match resetprop_service().set(name, value) {
        Ok(_) if sys_prop::get(name).as_deref() == Some(value) => true,
        Ok(_) => {
            warn!("{name} is not {value} after property_service write");
            false
        }
        Err(e) => {
            warn!("failed to set {name}={value} via property_service: {e}");
            false
        }
    }
}

/// AOSP CrashRecovery (PackageWatchdog/RescueParty), legacy sys.rescue_* props, HyperOS
/// RescuePartyPlus and Samsung's persistent rescue level. Leaving any of these elevated makes
/// the restarted system_server count the emulated boot as a boot-loop and issue a full reboot.
const CRASH_RECOVERY_PROPS: [&str; 17] = [
    "crashrecovery.rescue_boot_count",
    "crashrecovery.rescue_boot_start",
    "crashrecovery.boot_mitigation_count",
    "crashrecovery.boot_mitigation_start",
    "crashrecovery.attempting_reboot",
    "crashrecovery.attempting_factory_reset",
    "crashrecovery.max_rescue_level_attempted",
    "sys.rescue_boot_count",
    "sys.rescue_boot_start",
    "sys.boot_mitigation_start",
    "sys.boot_mitigation_count",
    "sys.attempting_reboot",
    "sys.attempting_factory_reset",
    "sys.max_rescue_level_attempted",
    "sys.rescue_level",
    "persist.sys.rescue_level",
    "sys.rescuepartyplus.temp_mitigation_count",
];

pub fn reset_crash_recovery_state() -> Result<()> {
    sys_prop::init().context("Failed to initialize system property API")?;
    let rp = resetprop();
    let rp_persistent = resetprop_persistent();
    step("reset crash recovery state");
    for prop in CRASH_RECOVERY_PROPS {
        let target = if prop.starts_with("persist.") {
            &rp_persistent
        } else {
            &rp
        };
        if !set_prop_verified(target, prop, "0") {
            warn!("failed to reset {prop}");
        }
    }
    // PackageWatchdog reloads the mitigation count from this file on every boot event.
    if let Err(e) = std::fs::write("/metadata/watchdog/mitigation_count.txt", "0") {
        warn!("failed to reset mitigation count metadata: {e}");
    }
    Ok(())
}

fn reset_boot_completed() -> Result<()> {
    sys_prop::init().context("Failed to initialize system property API")?;
    // Reset crash-recovery state first, so a boot-failure monitor never observes
    // sys.boot_completed=0 together with elevated counters.
    reset_crash_recovery_state()?;
    let rp = resetprop();
    // Set prop value to 0 in advance to ensure resetprop -w works
    step("reset boot complete prop to 0");
    if !set_prop_verified(&rp, "sys.boot_completed", "0") {
        bail!("Failed to set sys.boot_completed to 0");
    }
    Ok(())
}

fn restore_boot_completed() {
    let rp = resetprop();
    if !set_prop_verified(&rp, "sys.boot_completed", "1") {
        warn!("failed to restore sys.boot_completed to 1");
    }
}

fn wait_for_boot_completed() -> Result<()> {
    sys_prop::init().context("Failed to initialize system property API")?;
    let rp = resetprop();
    info!("waiting for boot complete");
    let completed = rp
        .wait(
            "sys.boot_completed",
            Some("0"),
            Some(BOOT_COMPLETED_TIMEOUT),
        )
        .context("wait for sys.boot_completed failed")?;
    if !completed {
        bail!(
            "timed out waiting for sys.boot_completed after {}s",
            BOOT_COMPLETED_TIMEOUT.as_secs()
        );
    }
    Ok(())
}

/// Run a service control binary without allowing it to block the reboot forever.
fn run_service_command_bounded(command: &str) -> Option<std::process::ExitStatus> {
    let mut child = match Command::new(command).env("PATH", DEFAULT_PATH).spawn() {
        Ok(child) => child,
        Err(e) => {
            warn!("failed to spawn {command}: {e}");
            return None;
        }
    };

    let deadline = Instant::now() + SERVICE_COMMAND_TIMEOUT;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Some(status),
            Ok(None) => {}
            Err(e) => {
                warn!("failed to wait for {command}: {e}");
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }

        if Instant::now() >= deadline {
            warn!(
                "{command} timed out after {}s",
                SERVICE_COMMAND_TIMEOUT.as_secs()
            );
            let _ = child.kill();
            let _ = child.wait();
            return None;
        }

        thread::sleep(Duration::from_millis(50));
    }
}

/// Stop or start the default Android userspace services.
///
/// Prefers AOSP's `/system/bin/{stop,start}` with an explicit PATH, then falls back to the
/// init control properties the binaries set themselves (`ctl.stop` / `ctl.start`), so it does
/// not depend on PATH or on the binary being present.
fn control_services(start: bool) -> bool {
    let name = if start { "start" } else { "stop" };
    let absolute = format!("/system/bin/{name}");
    let mut failures = Vec::new();
    for command in [absolute.as_str(), name] {
        append_soft_reboot_log(&format!("service control: {command}"));
        match run_service_command_bounded(command) {
            Some(status) if status.success() => {
                info!("{command} succeeded");
                append_soft_reboot_log(&format!("{command} succeeded"));
                return true;
            }
            Some(status) => {
                warn!("{command} exited with status: {status}");
                append_soft_reboot_log(&format!("{command} failed: {status}"));
                failures.push(format!("{command}: {status}"));
            }
            None => {
                append_soft_reboot_log(&format!("{command} timed out or could not start"));
                failures.push(format!("{command}: timeout/spawn failure"));
            }
        }
    }
    warn!("falling back to init control properties for {name}");
    append_soft_reboot_log(&format!("falling back to ctl.{name} properties"));

    let mut services: Vec<&str> = DEFAULT_SERVICES.to_vec();
    if !matches!(
        utils::getprop("ro.zygote").as_deref(),
        Some("zygote32" | "zygote64")
    ) {
        services.push("zygote_secondary");
    }
    if !start {
        services.reverse();
    }
    let prop = if start {
        c"ctl.start".to_owned()
    } else {
        c"ctl.stop".to_owned()
    };
    let mut ok = true;
    for service in services {
        let value = CString::new(service).expect("static service name");
        // SAFETY: both pointers are valid NUL-terminated strings
        let ret = unsafe { libc::__system_property_set(prop.as_ptr(), value.as_ptr()) };
        if ret != 0 {
            if service == "zygote_secondary" {
                info!("ctl for optional service {service} failed: {ret}");
            } else {
                warn!("failed to set ctl for {service}: {ret}");
                append_soft_reboot_log(&format!("ctl.{name} {service} failed: {ret}"));
                ok = false;
            }
        }
    }
    if !ok {
        error!("all methods to run {name} failed: {}", failures.join("; "));
        append_soft_reboot_log(&format!(
            "all methods to run {name} failed: {}",
            failures.join("; ")
        ));
    }
    ok
}

/// Wait until init reports the default services as stopped.
fn wait_for_services_stopped(timeout: Duration) -> bool {
    let _ = sys_prop::init();
    let services = [
        "zygote",
        "zygote_secondary",
        "surfaceflinger",
        "audioserver",
        "netd",
    ];
    let deadline = Instant::now() + timeout;
    loop {
        let mut running = Vec::new();
        for service in services {
            let prop = format!("init.svc.{service}");
            if matches!(
                sys_prop::get(&prop).as_deref(),
                Some("running" | "restarting" | "starting" | "stopping")
            ) {
                running.push(service);
            }
        }
        if running.is_empty() {
            return true;
        }
        if Instant::now() >= deadline {
            warn!(
                "services still running after {}s: {}",
                timeout.as_secs(),
                running.join(", ")
            );
            return false;
        }
        thread::sleep(Duration::from_millis(100));
    }
}

/// Verify that zygote actually came back after `start`; re-issue `start` a few times if not.
fn ensure_zygote_started() {
    let _ = sys_prop::init();
    for attempt in 1..=3 {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            match sys_prop::get("init.svc.zygote").as_deref() {
                Some("running" | "restarting" | "starting") | None => return,
                _ => {}
            }
            if Instant::now() >= deadline {
                break;
            }
            thread::sleep(Duration::from_millis(100));
        }
        warn!("zygote is not running after start (attempt {attempt})");
        append_soft_reboot_log(&format!(
            "zygote is not running after start (attempt {attempt})"
        ));
        if attempt < 3 && !control_services(true) {
            error!("failed to start services");
        }
    }
    warn!("zygote did not come back after 3 start attempts");
}

/// Start services in a background thread if post-fs-data takes longer than
/// POST_FS_DATA_WATCHDOG seconds, so a stuck script cannot leave the device frozen.
fn spawn_start_watchdog(done: Arc<AtomicBool>) {
    let _ = thread::Builder::new()
        .name("soft-reboot-watchdog".to_string())
        .spawn(move || {
            let deadline = Instant::now() + POST_FS_DATA_WATCHDOG;
            while Instant::now() < deadline {
                if done.load(Ordering::SeqCst) {
                    return;
                }
                thread::sleep(Duration::from_millis(200));
            }
            if done
                .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
                .is_err()
            {
                return;
            }
            warn!(
                "post-fs-data did not finish in {}s, starting services anyway",
                POST_FS_DATA_WATCHDOG.as_secs()
            );
            append_soft_reboot_log("post-fs-data watchdog timeout, starting services");
            if !control_services(true) {
                error!("failed to start services from watchdog");
            }
        });
}

pub fn soft_reboot() -> Result<()> {
    // check it avoid user click "soft_reboot" in manager when version mismatch
    if let Err(e) = ksucalls::ensure_uapi_version_matched() {
        error!("{e:#}, skip soft_reboot");
        return Ok(());
    }

    utils::daemonize_with(true, || -> Result<()> {
        let _ = std::fs::write(
            SOFT_REBOOT_LOG,
            format!("soft reboot started (pid {})\n", std::process::id()),
        );
        install_panic_logger();
        if let Err(e) = switch_mnt_ns(1) {
            // The Manager invokes soft reboot through `su -g` (global mount namespace) already;
            // failing to setns must not abort the reboot.
            warn!("failed to switch to init mount namespace, continuing: {e:#}");
            append_soft_reboot_log(&format!("switch_mnt_ns(1) failed: {e:#}"));
        }
        if let Err(e) = chdir("/") {
            warn!("failed to chdir to /: {e}");
        }
        Ok(())
    })?;

    step("emulating soft_reboot!");
    if let Err(e) = reset_boot_completed() {
        warn!("reset boot completed failed: {e:#}");
        append_soft_reboot_log(&format!("reset boot completed failed: {e:#}"));
    }

    // Do not call sync(2) here: on this Samsung/FUSE stack it can block in D
    // state and the known-good soft reboot sequence never performed one.
    // init and the service shutdown path flush what is needed.
    step("emulated-soft-reboot stage");
    run_stage(
        "emulated-soft-reboot",
        ScriptWait::Until(Instant::now() + defs::EMULATED_SOFT_REBOOT_TIMEOUT),
    );
    step("emulated-soft-reboot stage done");

    let mut waitsys = match Waitsys::spawn() {
        Ok(waitsys) => Some(waitsys),
        Err(error) => {
            warn!("failed to start waitsys: {error:#}");
            append_soft_reboot_log(&format!("failed to start waitsys: {error:#}"));
            None
        }
    };
    let wait_after_stop = waitsys.as_ref().is_some_and(|waitsys| {
        if let Err(error) = waitsys.wait_for_signal(1, defs::WAITSYS_READY_TIMEOUT) {
            warn!("waitsys failed to collect services: {error:#}");
            append_soft_reboot_log(&format!("waitsys failed to collect services: {error:#}"));
            false
        } else {
            true
        }
    });
    if !wait_after_stop {
        terminate_waitsys(&mut waitsys);
    }

    step("stop");
    if !control_services(false) {
        error!("failed to stop services, aborting soft reboot");
        restore_boot_completed();
        bail!("failed to stop services");
    }

    if let Some(waitsys) = waitsys.as_ref()
        && let Err(error) = waitsys.wait_for_signal(2, defs::WAITSYS_STOP_TIMEOUT)
    {
        warn!("waitsys failed while waiting for services to stop: {error:#}");
        append_soft_reboot_log(&format!(
            "waitsys failed while waiting for services to stop: {error:#}"
        ));
    }
    terminate_waitsys(&mut waitsys);
    // Even if waitsys is unavailable/timed out, wait for init to report the services stopped
    // before running post-fs-data and starting them again.
    let _ = wait_for_services_stopped(SERVICE_STOP_TIMEOUT);

    let start_done = Arc::new(AtomicBool::new(false));
    spawn_start_watchdog(Arc::clone(&start_done));

    step("post-fs-data");
    let post_fs_data = std::panic::catch_unwind(AssertUnwindSafe(on_post_fs_data));
    match post_fs_data {
        Ok(Ok(())) => {}
        Ok(Err(e)) => {
            error!("post-fs-data failed: {e:#}");
            append_soft_reboot_log(&format!("post-fs-data failed: {e:#}"));
        }
        Err(_) => {
            error!("post-fs-data panicked");
            append_soft_reboot_log("post-fs-data panicked");
        }
    }

    start_done.store(true, Ordering::SeqCst);
    step("start");
    if !control_services(true) {
        error!("failed to start services");
        append_soft_reboot_log("failed to start services");
    }
    ensure_zygote_started();

    step("services");
    on_services();
    if let Err(e) = wait_for_boot_completed() {
        warn!("wait for boot completed failed: {e:#}");
        append_soft_reboot_log(&format!("wait for boot completed failed: {e:#}"));
    }
    step("boot-completed");
    on_boot_completed();

    unsafe {
        _exit(0);
    }
}
