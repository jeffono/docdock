//! Launches associated apps through the shell.
use super::{files::hold_ancestry, recycle::shell_addresses};
use crate::error::Error;
use std::{
    io,
    path::{Component, Path, Prefix},
};
use tauri::AppHandle;
use tauri_plugin_opener::OpenerExt;
use windows::Win32::System::Com::{
    COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize,
};
use windows::Win32::UI::Shell::{
    SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW, ShellExecuteExW,
};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{HSTRING, PCWSTR};

/// The caller validates the path before entering this effect layer.
pub fn open_file(app: &AppHandle, path: &str) -> Result<(), Error> {
    app.opener()
        .open_path(path, None::<&str>)
        .map_err(Error::unexpected)
}

/// The caller holds the validated path through dispatch. Wait for the shell to hand off the path
/// before returning, since the associated app could be an already running process.
pub fn open_associated(path: &Path, configured: &Path) -> Result<(), Error> {
    let ordinary = shell_path(path);
    let ordinary_path = Path::new(&ordinary);
    reject_shell_namespace(ordinary_path)?;
    let configured = shell_path(configured);
    let drive_path = Path::new(&configured);
    let drive_alias = drive_path.is_absolute()
        && matches!(drive_path.components().next(), Some(Component::Prefix(prefix)) if matches!(prefix.kind(), Prefix::Disk(_)));
    let unc = matches!(ordinary_path.components().next(), Some(Component::Prefix(prefix)) if matches!(prefix.kind(), Prefix::UNC(..)));
    let same_target = ordinary_path.is_absolute()
        && ordinary_path
            .canonicalize()
            .is_ok_and(|found| found == path);
    let (file, _held_alias) =
        if drive_alias && (!same_target || (unc && shell_addresses(path) != Some(true))) {
            // WinFsp's canonical UNC name may be invisible to the shell. Hold the DOS alias's
            // directories too, and check that it still reaches the validated file.
            reject_shell_namespace(drive_path)?;
            let held = hold_ancestry(drive_path.parent().ok_or(Error::InvalidPath)?)?;
            if drive_path.canonicalize()? != path {
                return Err(Error::OutsideFolder);
            }
            (HSTRING::from(configured), held)
        } else if same_target {
            (HSTRING::from(ordinary), Vec::new())
        } else {
            return Err(Error::OutsideFolder);
        };
    std::thread::scope(|scope| {
        scope
            .spawn(|| {
                in_apartment(|| {
                    let mut info = SHELLEXECUTEINFOW {
                        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
                        fMask: SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
                        lpVerb: PCWSTR::null(),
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

/// Explorer interprets a suffix of this form as a namespace extension, even on a plain directory.
pub(crate) fn reject_shell_namespace(path: &Path) -> Result<(), Error> {
    if path.to_string_lossy().split(['\\', '/']).any(|name| {
        name.trim_end_matches([' ', '.'])
            .rsplit_once(".{")
            .is_some_and(|(_, suffix)| suffix.ends_with('}'))
    }) {
        return Err(Error::InvalidPath);
    }
    Ok(())
}

/// The shell parses ordinary paths: a canonical path's `\\?\` prefix is removed,
/// `\\?\UNC\server\share` becomes `\\server\share`, and `/`, which it refuses, becomes `\`.
pub(super) fn shell_path(path: &Path) -> String {
    let path = path.to_string_lossy().replace('/', r"\");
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
