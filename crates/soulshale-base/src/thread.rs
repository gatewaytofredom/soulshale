//! Scheduling priority of the calling thread.

/// Sets the calling thread's nice value (Linux; elsewhere nothing happens). Raising it needs no
/// rights; lowering it below the current value usually does and fails then.
///
/// # Errors
/// When the system does not allow it (a sandbox or seccomp filter, or a lower value without
/// the right to).
pub fn set_nice(nice: i32) -> std::io::Result<()> {
    #[cfg(target_os = "linux")]
    {
        // SAFETY: plain syscalls on the calling thread.
        unsafe {
            let tid = libc::syscall(libc::SYS_gettid);
            let tid = libc::id_t::try_from(tid).map_err(std::io::Error::other)?;
            if libc::setpriority(libc::PRIO_PROCESS, tid, nice) != 0 {
                return Err(std::io::Error::last_os_error());
            }
        }
    }
    #[cfg(not(target_os = "linux"))]
    let _ = nice;
    Ok(())
}

/// The calling thread's nice value (0 where it cannot be read).
pub fn nice() -> i32 {
    #[cfg(target_os = "linux")]
    {
        // SAFETY: plain syscalls on the calling thread; `errno` is cleared first because -1 is
        // also a valid result.
        unsafe {
            let tid = libc::syscall(libc::SYS_gettid);
            let Ok(tid) = libc::id_t::try_from(tid) else {
                return 0;
            };
            *libc::__errno_location() = 0;
            let nice = libc::getpriority(libc::PRIO_PROCESS, tid);
            if *libc::__errno_location() == 0 {
                return nice;
            }
        }
    }
    0
}
