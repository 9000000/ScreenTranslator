/// Hints the operating system to release unused transient pages (OpenGL buffers,
/// OCR scratch allocations, decoded screenshots) back to the system when idle.
pub fn trim_working_set() {
    #[cfg(target_os = "windows")]
    {
        #[link(name = "kernel32")]
        extern "system" {
            fn GetCurrentProcess() -> *mut core::ffi::c_void;
            fn SetProcessWorkingSetSize(
                h_process: *mut core::ffi::c_void,
                dw_minimum_working_set_size: usize,
                dw_maximum_working_set_size: usize,
            ) -> i32;
        }
        unsafe {
            let handle = GetCurrentProcess();
            let _ = SetProcessWorkingSetSize(handle, usize::MAX, usize::MAX);
        }
    }
}
