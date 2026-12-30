use anyhow::{Context, Result};
use log::{info, warn};
use rustix::cstr;
use std::{
    ffi::CString,
    fs::OpenOptions,
    io::Write,
    process::Command,
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use crate::module::{ScriptWait, handle_updated_modules, prune_modules};
use crate::{assets, defs, init_event, metamodule, restorecon, soft_reboot, utils};

const LATE_LOAD_LOG: &str = "/data/adb/ksu/log/late-load.log";

fn dump_process_info(label: &str) {
    use rustix::process::{getgid, getgroups, getpid, getuid};

    let pid = getpid().as_raw_nonzero();
    let uid = getuid().as_raw();
    let gid = getgid().as_raw();
    let groups: Vec<String> = getgroups()
        .unwrap_or_default()
        .iter()
        .map(|g| g.as_raw().to_string())
        .collect();
    let selinux = std::fs::read_to_string("/proc/self/attr/current")
        .unwrap_or_else(|_| "unknown".to_string());
    let seccomp = std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| {
            s.lines()
                .find(|l| l.starts_with("Seccomp:"))
                .map(|l| l.trim().to_string())
        })
        .unwrap_or_else(|| "unknown".to_string());

    info!(
        "[{label}] pid={pid}, uid={uid}, gid={gid}, groups=[{}], selinux={}, {seccomp}",
        groups.join(","),
        selinux.trim(),
    );
}

fn append_late_load_log(message: &str) {
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    if let Some(parent) = std::path::Path::new(LATE_LOAD_LOG).parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(mut file) = OpenOptions::new()
        .create(true)
        .append(true)
        .open(LATE_LOAD_LOG)
    {
        let _ = writeln!(file, "[{timestamp}] {message}");
    }
}

fn set_init_control(command: &str, service: &str) -> Result<()> {
    let command = CString::new(command)?;
    let service = CString::new(service)?;
    // SAFETY: both C strings are NUL-terminated and live for the call.
    let ret = unsafe { libc::__system_property_set(command.as_ptr(), service.as_ptr()) };
    if ret != 0 {
        anyhow::bail!("__system_property_set failed for ctl command ({ret})");
    }
    Ok(())
}

/// Legacy post-fs-data modules start daemons that expect to be present before
/// zygote starts. In late-load mode zygote is already running, so after their
/// service hooks have had a moment to start, ask init to restart zygote once.
fn restart_zygote_for_legacy_modules() {
    append_late_load_log(
        "legacy post-fs-data module stage ran; waiting 5s for service-stage daemons",
    );
    info!("legacy late-load compatibility stage ran; waiting for service daemons");
    thread::sleep(Duration::from_secs(5));

    if utils::getprop("sys.boot_completed").as_deref() != Some("1") {
        append_late_load_log("boot is not completed; skipping zygote restart");
        return;
    }

    // A deliberate zygote/system-server restart must not be counted as a boot loop.
    if let Err(e) = soft_reboot::reset_crash_recovery_state() {
        warn!("failed to reset crash recovery before zygote restart: {e:#}");
        append_late_load_log(&format!("crash recovery reset failed: {e:#}"));
    }

    for service in ["zygote", "zygote_secondary"] {
        let state_prop = format!("init.svc.{service}");
        if service == "zygote_secondary" && utils::getprop(&state_prop).is_none() {
            continue;
        }

        append_late_load_log(&format!("requesting ctl.restart {service}"));
        if let Err(e) = set_init_control("ctl.restart", service) {
            warn!("failed to restart {service} via property: {e:#}");
            append_late_load_log(&format!("property restart failed for {service}: {e:#}"));
            let status = Command::new("/system/bin/setprop")
                .args(["ctl.restart", service])
                .status();
            append_late_load_log(&format!("setprop fallback for {service}: {status:?}"));
        }
    }

    append_late_load_log("zygote restart requested; Manager will be restarted by Android");
    info!("zygote restart requested for late-load module activation");
}

pub fn run(package_name: &String, kmi: Option<String>, allow_shell: bool) -> Result<()> {
    utils::daemonize(false)?;
    info!("late-load command triggered!");
    dump_process_info("late-load start");

    // 1. Check if KernelSU is already loaded
    if ksuinit::has_kernelsu() {
        info!("KernelSU already loaded, skip loading ko");
    } else {
        // 2. Detect current KMI version
        let kmi = kmi.map_or_else(
            || crate::boot_patch::get_current_kmi().context("Failed to detect current KMI version"),
            Ok,
        )?;
        info!("Detected KMI: {kmi}");

        // 3. Get kernelsu.ko from embedded assets
        let ko_name = format!("{kmi}_kernelsu.ko");
        let ko_data = assets::get_asset_data(&ko_name)
            .with_context(|| format!("Failed to get {ko_name} from assets"))?;

        // 4. Load kernelsu.ko from memory with manual relocation
        info!("Loading kernelsu.ko for KMI {kmi}...");
        // bundled flag is meaningless in jailbreak mode since we can't flash boot to update it.
        let params = if allow_shell {
            cstr!("allow_shell=1")
        } else {
            cstr!("")
        };
        ksuinit::load_module(&ko_data, params).context("Failed to load kernelsu.ko")?;
        info!("kernelsu.ko loaded successfully!");
        dump_process_info("after load_module");
    }

    // We need to reset stdin/stdout/stderr; otherwise, sending file descriptors via cmd transactions
    // will be blocked by SELinux because its fsec->sid is still u:r:su:s0 instead of u:r:ksu:s0.
    utils::reset_std()?;

    // Late-load inherits the caller's mount namespace, so switch to init's.
    utils::switch_mnt_ns(1).context("Failed to switch to init mount namespace")?;

    utils::umask(0);

    if let Err(e) = crate::module_config::clear_all_temp_configs() {
        warn!("clear temp configs failed: {e}");
    }

    utils::install(None, None).context("Failed to install ksud")?;

    crate::module::init_module_dirs();
    crate::hot_install::clean_trash();

    // 5. Handle module updates
    if let Err(e) = handle_updated_modules() {
        warn!("handle updated modules failed: {e}");
    }

    if let Err(e) = prune_modules() {
        warn!("prune modules failed: {e}");
    }

    if let Err(e) = restorecon::restorecon() {
        warn!("restorecon failed: {e}");
    }

    // 6. Load SELinux rules
    if crate::module::load_sepolicy_rule().is_err() {
        warn!("load sepolicy.rule failed");
    }

    if let Err(e) = crate::profile::apply_sepolies() {
        warn!("apply root profile sepolicy failed: {e}");
    }

    // 7. Initialize features
    crate::feature::init_forced_features();
    if let Err(e) = crate::feature::init_features() {
        warn!("init features failed: {e}");
    }

    // 8. Execute native late-load scripts, replaying post-fs-data.sh for
    // legacy modules that do not provide a late-load replacement.
    let wait = ScriptWait::Until(Instant::now() + defs::BOOT_STAGE_TIMEOUT);
    append_late_load_log("late-load stage start");
    let late_load_result = init_event::run_late_load_stage(wait);
    append_late_load_log(&format!(
        "late-load stage done (legacy post-fs-data={})",
        late_load_result.legacy_post_fs_data
    ));

    // 9. Load system.prop
    if let Err(e) = crate::module::load_system_prop() {
        warn!("load system.prop failed: {e}");
    }

    // 10. Execute metamodule mount script (OverlayFS)
    if let Err(e) = metamodule::exec_mount_script(defs::MODULE_DIR) {
        warn!("execute metamodule mount failed: {e}");
    }

    // 11. Execute post-mount stage scripts using the same deadline
    init_event::run_stage("post-mount", wait);

    // 12. Execute service stage scripts (non-blocking)
    append_late_load_log("service stage start");
    init_event::run_stage("service", ScriptWait::NoWait);
    append_late_load_log("service stage spawned");

    // 13. Execute boot-completed stage scripts (non-blocking)
    init_event::run_stage("boot-completed", ScriptWait::NoWait);

    // 14. Legacy Zygisk/LSPosed modules need a fresh zygote after their daemons
    // are started. Restarting zygote also restarts the Manager, so only use
    // the explicit Manager relaunch when no zygote restart was requested.
    if late_load_result.legacy_post_fs_data {
        restart_zygote_for_legacy_modules();
    } else {
        // Restart Manager so it gets a fresh ksu fd from the newly loaded kernel module.
        append_late_load_log("restarting Manager");
        info!("Restarting KernelSU Manager {package_name}...");
        let _ = Command::new("am")
            .args(["force-stop", package_name])
            .status();
        let _ = Command::new("am")
            .args([
                "start",
                "-n",
                &format!("{package_name}/me.weishu.kernelsu.ui.MainActivity"),
            ])
            .status();
    }

    append_late_load_log("late-load finished");
    Ok(())
}
