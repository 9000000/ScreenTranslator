use libloading::{Library, Symbol};
use std::ffi::{CStr, c_char, c_int, c_uchar, c_void};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use tracing::{debug, info};

pub type TessBaseAPI = c_void;

/// Tesseract OEM enum values (`tesseract/capi.h`).
pub const OEM_DEFAULT: c_int = 3;
/// Tesseract PSM_AUTO (`tesseract/capi.h`).
pub const PSM_AUTO: c_int = 3;

pub struct TesseractApi {
    _lib: Library,
    pub version: unsafe extern "C" fn() -> *const c_char,
    pub create: unsafe extern "C" fn() -> *mut TessBaseAPI,
    pub delete: unsafe extern "C" fn(*mut TessBaseAPI),
    pub init2: unsafe extern "C" fn(*mut TessBaseAPI, *const c_char, *const c_char, c_int) -> c_int,
    pub set_page_seg_mode: unsafe extern "C" fn(*mut TessBaseAPI, c_int),
    pub set_image: unsafe extern "C" fn(
        *mut TessBaseAPI,
        *const c_uchar,
        c_int,
        c_int,
        c_int,
        c_int,
    ),
    pub get_utf8_text: unsafe extern "C" fn(*mut TessBaseAPI) -> *mut c_char,
    pub mean_text_conf: unsafe extern "C" fn(*mut TessBaseAPI) -> c_int,
    pub clear: unsafe extern "C" fn(*mut TessBaseAPI),
    pub delete_text: unsafe extern "C" fn(*mut c_char),
}

// Safety: Function pointers inside loaded dynamic library are thread-safe to share;
// individual TessBaseAPI instances are owned per worker thread.
unsafe impl Send for TesseractApi {}
unsafe impl Sync for TesseractApi {}

static TESSERACT_API: OnceLock<Result<TesseractApi, String>> = OnceLock::new();

pub fn get_api() -> Result<&'static TesseractApi, String> {
    TESSERACT_API
        .get_or_init(load_tesseract_library)
        .as_ref()
        .map_err(|e| e.clone())
}

pub fn tesseract_version() -> Option<String> {
    let api = get_api().ok()?;
    unsafe {
        let ptr = (api.version)();
        if ptr.is_null() {
            None
        } else {
            Some(CStr::from_ptr(ptr).to_string_lossy().into_owned())
        }
    }
}

fn candidate_library_paths() -> Vec<PathBuf> {
    let mut paths = Vec::new();

    if let Ok(explicit) = std::env::var("ST_TESSERACT_LIB") {
        if !explicit.trim().is_empty() {
            paths.push(PathBuf::from(explicit));
        }
    }

    #[cfg(target_os = "windows")]
    {
        let dll_names = [
            "libtesseract-5.5.dll",
            "libtesseract-5.dll",
            "tesseract55.dll",
            "tesseract54.dll",
            "tesseract53.dll",
            "tesseract52.dll",
            "tesseract.dll",
        ];

        let mut search_dirs = Vec::new();
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                search_dirs.push(dir.to_path_buf());
            }
        }
        search_dirs.push(PathBuf::from(r"C:\msys64\ucrt64\bin"));
        search_dirs.push(PathBuf::from(r"C:\msys64\mingw64\bin"));
        search_dirs.push(PathBuf::from(r"C:\Program Files\Tesseract-OCR"));
        search_dirs.push(PathBuf::from(r"C:\vcpkg\installed\x64-windows\bin"));

        for dir in &search_dirs {
            // Dynamically discover any libtesseract-5*.dll (e.g., 5.5, 5.6, etc.)
            if let Ok(entries) = std::fs::read_dir(dir) {
                let mut found: Vec<PathBuf> = entries
                    .flatten()
                    .map(|e| e.path())
                    .filter(|p| {
                        p.file_name()
                            .and_then(|n| n.to_str())
                            .map(|n| {
                                let l = n.to_ascii_lowercase();
                                (l.starts_with("libtesseract-5") || l.starts_with("tesseract5"))
                                    && l.ends_with(".dll")
                            })
                            .unwrap_or(false)
                    })
                    .collect();
                found.sort();
                found.reverse();
                paths.extend(found);
            }
            for name in &dll_names {
                paths.push(dir.join(name));
            }
        }

        // Finally try bare DLL names via OS PATH
        for name in &dll_names {
            paths.push(PathBuf::from(name));
        }
    }

    #[cfg(not(target_os = "windows"))]
    {
        let so_names = [
            "libtesseract.so.5",
            "libtesseract.so",
            "libtesseract.dylib",
        ];
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                for name in &so_names {
                    paths.push(dir.join(name));
                }
            }
        }
        for name in &so_names {
            paths.push(PathBuf::from(name));
        }
    }

    paths
}

#[cfg(target_os = "windows")]
fn ensure_dll_dir_in_path(lib_path: &Path) {
    if let Some(parent) = lib_path.parent() {
        if parent.as_os_str().is_empty() || !parent.is_dir() {
            return;
        }
        if let Ok(cur_path) = std::env::var("PATH") {
            let parent_str = parent.to_string_lossy();
            if !cur_path
                .split(';')
                .any(|p| p.eq_ignore_ascii_case(&parent_str))
            {
                let new_path = format!("{parent_str};{cur_path}");
                // Safety: Called inside OnceLock initialization before spawning OCR threads.
                unsafe { std::env::set_var("PATH", new_path) };
            }
        }
    }
}

#[cfg(not(target_os = "windows"))]
fn ensure_dll_dir_in_path(_lib_path: &Path) {}

fn load_tesseract_library() -> Result<TesseractApi, String> {
    let mut errors = Vec::new();
    for path in candidate_library_paths() {
        // Skip absolute paths that don't exist to avoid noisy errors
        if path.is_absolute() && !path.exists() {
            continue;
        }
        ensure_dll_dir_in_path(&path);
        debug!("Trying Tesseract shared library: {}", path.display());
        match unsafe { Library::new(&path) } {
            Ok(lib) => {
                match unsafe { load_symbols(lib) } {
                    Ok(api) => {
                        let ver = unsafe {
                            let p = (api.version)();
                            if p.is_null() {
                                "unknown".to_string()
                            } else {
                                CStr::from_ptr(p).to_string_lossy().into_owned()
                            }
                        };
                        info!("Loaded Tesseract {} from {}", ver, path.display());
                        return Ok(api);
                    }
                    Err(e) => errors.push(format!("{}: symbol error: {e}", path.display())),
                }
            }
            Err(e) => errors.push(format!("{}: {e}", path.display())),
        }
    }

    Err(format!(
        "Failed to load Tesseract 5 shared library. Tried candidates:\n{}",
        errors.join("\n")
    ))
}

unsafe fn load_symbols(lib: Library) -> Result<TesseractApi, String> {
    macro_rules! load {
        ($name:literal, $ty:ty) => {{
            let sym: Symbol<'_, $ty> = lib
                .get($name)
                .map_err(|e| format!("missing symbol {:?}: {e}", std::str::from_utf8($name)))?;
            *sym
        }};
    }

    let version = load!(b"TessVersion\0", unsafe extern "C" fn() -> *const c_char);
    let create = load!(b"TessBaseAPICreate\0", unsafe extern "C" fn() -> *mut TessBaseAPI);
    let delete = load!(b"TessBaseAPIDelete\0", unsafe extern "C" fn(*mut TessBaseAPI));
    let init2 = load!(
        b"TessBaseAPIInit2\0",
        unsafe extern "C" fn(*mut TessBaseAPI, *const c_char, *const c_char, c_int) -> c_int
    );
    let set_page_seg_mode = load!(
        b"TessBaseAPISetPageSegMode\0",
        unsafe extern "C" fn(*mut TessBaseAPI, c_int)
    );
    let set_image = load!(
        b"TessBaseAPISetImage\0",
        unsafe extern "C" fn(*mut TessBaseAPI, *const c_uchar, c_int, c_int, c_int, c_int)
    );
    let get_utf8_text = load!(
        b"TessBaseAPIGetUTF8Text\0",
        unsafe extern "C" fn(*mut TessBaseAPI) -> *mut c_char
    );
    let mean_text_conf = load!(
        b"TessBaseAPIMeanTextConf\0",
        unsafe extern "C" fn(*mut TessBaseAPI) -> c_int
    );
    let clear = load!(b"TessBaseAPIClear\0", unsafe extern "C" fn(*mut TessBaseAPI));
    let delete_text = load!(b"TessDeleteText\0", unsafe extern "C" fn(*mut c_char));

    Ok(TesseractApi {
        _lib: lib,
        version,
        create,
        delete,
        init2,
        set_page_seg_mode,
        set_image,
        get_utf8_text,
        mean_text_conf,
        clear,
        delete_text,
    })
}
