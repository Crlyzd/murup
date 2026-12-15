use windows::Win32::System::Threading::{GetCurrentProcess, SetProcessWorkingSetSize};

/// Hints to Windows to trim cold physical pages from the process working set when idle.
pub fn trim_working_set() {
    // SAFETY: `GetCurrentProcess()` returns the valid pseudo-handle (`-1`) for the current
    // process, and passing `(usize::MAX, usize::MAX)` (`(SIZE_T)-1`) is the documented Win32
    // sentinel instructing `SetProcessWorkingSetSize` to empty unused pages from the working
    // set without freeing or corrupting active virtual allocations.
    let _ = unsafe { SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX) };
}
