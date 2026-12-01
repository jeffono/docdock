//! Launches associated apps through the shell.
use crate::error::Error;
use std::{io, path::Path};
use tauri::AppHandle;
use tauri_plugin_opener::OpenerExt;
use windows::Win32::System::Com::{
    COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize,
};
use windows::Win32::UI::Shell::{
    SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW, ShellExecuteExW,
};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{HSTRING, PCWSTR, w};

/// The caller validates the path before entering this effect layer.
pub fn open_file(app: &AppHandle, path: &str) -> Result<(), Error> {
    app.opener()
        .open_path(path, None::<&str>)
        .map_err(Error::unexpected)
}

/// The caller holds the validated path through dispatch. Wait for the shell to hand off the path
/// before returning, since the associated app could be an already running process.
pub fn open_associated(path: &Path) -> Result<(), Error> {
    let ordinary = shell_path(path);
    if Path::new(&ordinary).canonicalize()? != path {
        return Err(Error::OutsideFolder);
    }
    let file = HSTRING::from(ordinary);
    std::thread::scope(|scope| {
        scope
            .spawn(|| {
                in_apartment(|| {
                    let mut info = SHELLEXECUTEINFOW {
                        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
                        fMask: SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
                        lpVerb: w!("open"),
                        lpFile: PCWSTR(file.as_ptr()),
                        nShow: SW_SHOWNORMAL.0,
                        ..Default::default()
                    };
                    // The strings and structure live through the synchronous shell call.
                    unsafe { ShellExecuteExW(&mut info) }.map_err(io::Error::other)
                })
            })
            .join()
    })
    .map_err(|_| Error::unexpected("opening the associated app panicked"))?
    .map_err(Error::from)
}

/// The shell parses ordinary paths: a canonical path's `\\?\` prefix is removed, and
/// `\\?\UNC\server\share` becomes `\\server\share`.
pub(super) fn shell_path(path: &Path) -> String {
    let path = path.to_string_lossy();
    if let Some(share) = path.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{share}")
    } else {
        path.strip_prefix(r"\\?\").unwrap_or(&path).to_owned()
    }
}

pub(super) fn in_apartment<T>(work: impl FnOnce() -> io::Result<T>) -> io::Result<T> {
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) }
        .ok()
        .map_err(io::Error::other)?;
    let result = work();
    unsafe { CoUninitialize() };
    result
}
