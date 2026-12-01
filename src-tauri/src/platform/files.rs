//! Thin Win32 file layer for replacing notes without losing a concurrent external write.

use std::ffi::{OsStr, OsString};
use std::fs::{File, OpenOptions};
use std::io;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::path::Path;
use windows::Win32::Foundation::{ERROR_SHARING_VIOLATION, HANDLE};
use windows::Win32::Storage::FileSystem::{
    DELETE, FILE_DISPOSITION_INFO, FILE_GENERIC_READ, FileDispositionInfo, MOVEFILE_WRITE_THROUGH,
    MoveFileExW, REPLACE_FILE_FLAGS, ReplaceFileW, SetFileInformationByHandle,
};
use windows::core::HSTRING;

/// Rejects links and prevents directory replacement until the returned handle is dropped. Hold every
/// ancestor too, from the volume root down. Opened without following reparse points, `is_dir` is false
/// only for name-surrogate tags (junctions, symlinks, mount points): cloud placeholders such as
/// OneDrive folders are reparse points too and must keep working.
pub fn hold_directory(path: &Path) -> io::Result<File> {
    use windows::Win32::Storage::FileSystem::{
        FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_READ, FILE_SHARE_WRITE,
    };
    let file = OpenOptions::new()
        // Metadata-only access (0) does not participate in Windows sharing checks.
        .access_mode(FILE_GENERIC_READ.0)
        .share_mode((FILE_SHARE_READ | FILE_SHARE_WRITE).0)
        .custom_flags((FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT).0)
        .open(path)?;
    let metadata = file.metadata()?;
    if !metadata.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "folder is a link or not a folder",
        ));
    }
    Ok(file)
}

/// Opens a folder through links and mount points, so the handle is on the volume that really holds
/// it, and keeps it from being renamed or deleted while the handle lives. Reading access includes
/// listing: a folder whose ACL refuses listing fails to open.
pub fn open_folder(path: &Path) -> io::Result<File> {
    use windows::Win32::Storage::FileSystem::{
        FILE_FLAG_BACKUP_SEMANTICS, FILE_SHARE_READ, FILE_SHARE_WRITE,
    };
    OpenOptions::new()
        .access_mode(FILE_GENERIC_READ.0)
        .share_mode((FILE_SHARE_READ | FILE_SHARE_WRITE).0)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0)
        .open(path)
}

/// Opens a regular file without following a symlink at its name. The caller holds its parents.
pub fn open_plain_file(path: &Path) -> io::Result<File> {
    plain_file(path, &mut OpenOptions::new())
}

/// Keeps a pathname stable until the associated app has been asked to open it.
pub fn hold_plain_file(path: &Path) -> io::Result<File> {
    use windows::Win32::Storage::FileSystem::{FILE_SHARE_READ, FILE_SHARE_WRITE};
    plain_file(
        path,
        OpenOptions::new().share_mode((FILE_SHARE_READ | FILE_SHARE_WRITE).0),
    )
}

fn plain_file(path: &Path, options: &mut OpenOptions) -> io::Result<File> {
    use windows::Win32::Storage::FileSystem::FILE_FLAG_OPEN_REPARSE_POINT;
    let file = options
        .read(true)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0)
        .open(path)?;
    if !file.metadata()?.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "not a regular file",
        ));
    }
    Ok(file)
}

/// Where `file` really is, links resolved, in the form `fs::canonicalize` answers, which asks the
/// same of the path it opens.
pub fn final_path(file: &File) -> io::Result<std::path::PathBuf> {
    use windows::Win32::Storage::FileSystem::{
        FILE_NAME_NORMALIZED, GETFINALPATHNAMEBYHANDLE_FLAGS, GetFinalPathNameByHandleW,
        VOLUME_NAME_DOS,
    };
    let mut buffer = vec![0u16; 512];
    loop {
        // SAFETY: the handle lives as long as `file`, and the buffer is a valid slice.
        let length = unsafe {
            GetFinalPathNameByHandleW(
                HANDLE(file.as_raw_handle()),
                &mut buffer,
                GETFINALPATHNAMEBYHANDLE_FLAGS(FILE_NAME_NORMALIZED.0 | VOLUME_NAME_DOS.0),
            )
        } as usize;
        if length == 0 {
            return Err(io::Error::last_os_error());
        }
        // Too small, it answers the size needed, counting the terminator.
        if length < buffer.len() {
            buffer.truncate(length);
            return Ok(OsString::from_wide(&buffer).into());
        }
        buffer.resize(length, 0);
    }
}

/// Rejects links and prevents directory swaps in `dir` and every folder above it while the handles live.
pub fn hold_ancestry(dir: &Path) -> io::Result<Vec<File>> {
    hold_from_top(dir, hold_directory)
}

/// Some network file systems, such as a Cryptomator vault mounted through WinFsp, expose a share whose
/// top levels cannot be opened (`\\cryptomator-vault\<id>\` fails with ERROR_BAD_NETPATH). Those levels
/// are skipped: no local process can rename a network share root. Only the topmost levels may be
/// skipped, and never `dir` itself.
fn hold_from_top<T>(dir: &Path, hold: impl Fn(&Path) -> io::Result<T>) -> io::Result<Vec<T>> {
    use windows::Win32::Foundation::{ERROR_BAD_NET_NAME, ERROR_BAD_NETPATH};
    let mut held = Vec::new();
    for folder in dir.ancestors().collect::<Vec<_>>().into_iter().rev() {
        match hold(folder) {
            Ok(handle) => held.push(handle),
            Err(error)
                if held.is_empty()
                    && folder != dir
                    && [ERROR_BAD_NETPATH.0, ERROR_BAD_NET_NAME.0]
                        .map(|code| Some(code as i32))
                        .contains(&error.raw_os_error()) => {}
            Err(error) => return Err(error),
        }
    }
    Ok(held)
}

/// The longest file name Windows accepts, in UTF-16 units.
pub const MAX_NAME: usize = 255;

/// `name` cut to at most `units` UTF-16 units, never between the halves of a surrogate pair.
pub fn fit_name(name: &OsStr, units: usize) -> OsString {
    let mut wide: Vec<u16> = name.encode_wide().collect();
    if wide.len() > units {
        let low = (0xDC00..0xE000).contains(&wide[units]);
        wide.truncate(if low && units > 0 { units - 1 } else { units });
    }
    OsString::from_wide(&wide)
}

/// Win32 failures arrive as `HRESULT_FROM_WIN32`; the low word is the Win32 code.
fn os_error(error: windows::core::Error) -> io::Error {
    io::Error::from_raw_os_error(error.code().0 & 0xFFFF)
}

/// `ReplaceFileW`: `replacement` takes the name, attributes, ACL and creation time of `target`, and
/// the file that was at `target` moves to `backup`, which must not exist. Metadata errors are not
/// ignored: a note whose ACL cannot be carried over must not become more open; it fails unchanged.
pub fn replace_file(target: &Path, replacement: &Path, backup: &Path) -> io::Result<()> {
    let flags = REPLACE_FILE_FLAGS(0);
    let (target, replacement, backup) = (
        HSTRING::from(target),
        HSTRING::from(replacement),
        HSTRING::from(backup),
    );
    unsafe { ReplaceFileW(&target, &replacement, &backup, flags, None, None) }.map_err(os_error)
}

/// Renames `from` to `to`; fails if `to` exists.
pub fn move_new(from: &Path, to: &Path) -> io::Result<()> {
    let (from, to) = (HSTRING::from(from), HSTRING::from(to));
    unsafe { MoveFileExW(&from, &to, MOVEFILE_WRITE_THROUGH) }.map_err(os_error)
}

/// The volume and file index of an open file or folder: they follow it through renames and moves on
/// its volume, and another item that takes its path later has others.
pub fn file_id(file: &File) -> io::Result<String> {
    use windows::Win32::Storage::FileSystem::{
        BY_HANDLE_FILE_INFORMATION, GetFileInformationByHandle,
    };
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: the handle lives as long as `file`, and `info` is a valid out parameter.
    unsafe { GetFileInformationByHandle(HANDLE(file.as_raw_handle()), &mut info) }
        .map_err(os_error)?;
    Ok(format!(
        "{:08x}-{:08x}{:08x}",
        info.dwVolumeSerialNumber, info.nFileIndexHigh, info.nFileIndexLow
    ))
}

/// Opens the note or folder at `path` to move it, without following a link at its name: while the
/// handle lives, no other process can rename, replace or delete it, so the item checked through the
/// handle is the one `rename_open` moves. Others can still read and write it, and open what a folder
/// holds. Fails with a sharing violation while another handle that does not share deletion is open.
pub fn open_to_move(path: &Path, folder: bool) -> io::Result<File> {
    use windows::Win32::Storage::FileSystem::{
        FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_READ, FILE_SHARE_WRITE,
    };
    let file = OpenOptions::new()
        .access_mode((FILE_GENERIC_READ | DELETE).0)
        // Without `FILE_SHARE_DELETE`: nobody else can open it to rename or delete it.
        .share_mode((FILE_SHARE_READ | FILE_SHARE_WRITE).0)
        .custom_flags((FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT).0)
        .open(path)?;
    let metadata = file.metadata()?;
    let expected = if folder {
        metadata.is_dir()
    } else {
        metadata.is_file()
    };
    if !expected {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "a link, or not the kind of item expected",
        ));
    }
    Ok(file)
}

/// Renames the item `file`, from `open_to_move`, to `to`, a full path on its volume; fails if `to`
/// exists, as `move_new` does, and allows a case-only change of its own name.
pub fn rename_open(file: &File, to: &Path) -> io::Result<()> {
    use windows::Win32::Storage::FileSystem::{FILE_RENAME_INFO, FileRenameInfo};
    let name: Vec<u16> = to.as_os_str().encode_wide().chain([0]).collect();
    let offset = std::mem::offset_of!(FILE_RENAME_INFO, FileName);
    let size = offset + name.len() * size_of::<u16>();
    // u64 units keep the structure's alignment; it is zeroed: no replacing, no root directory.
    let mut buffer = vec![0u64; size.div_ceil(size_of::<u64>())];
    let info = buffer.as_mut_ptr().cast::<FILE_RENAME_INFO>();
    // SAFETY: the buffer is aligned for and at least `size` bytes long, holding the structure and the
    // name with its terminator after `FileName`'s offset; the handle lives as long as `file`.
    unsafe {
        (*info).FileNameLength = ((name.len() - 1) * size_of::<u16>()) as u32;
        std::ptr::copy_nonoverlapping(
            name.as_ptr(),
            info.cast::<u8>().add(offset).cast::<u16>(),
            name.len(),
        );
        SetFileInformationByHandle(
            HANDLE(file.as_raw_handle()),
            FileRenameInfo,
            info.cast(),
            size as u32,
        )
    }
    .map_err(os_error)
}

/// The failure of a rename while another handle is open on the file, or below the folder, renamed.
pub fn in_use(error: &io::Error) -> bool {
    use windows::Win32::Foundation::ERROR_ACCESS_DENIED;
    [ERROR_ACCESS_DENIED, ERROR_SHARING_VIOLATION]
        .map(|code| Some(code.0 as i32))
        .contains(&error.raw_os_error())
}

/// Opens `path` for reading and deletion without sharing: no other handle was open, and none can be
/// opened while the file lives. `None` when another handle is open.
pub fn open_exclusive(path: &Path) -> io::Result<Option<File>> {
    let opened = OpenOptions::new()
        .access_mode((FILE_GENERIC_READ | DELETE).0)
        .share_mode(0)
        .open(path);
    match opened {
        Ok(file) => Ok(Some(file)),
        Err(e) if e.raw_os_error() == Some(ERROR_SHARING_VIOLATION.0 as i32) => Ok(None),
        Err(e) => Err(e),
    }
}

/// Deletes a file from `open_exclusive` when it is closed.
pub fn delete_on_close(file: &File) -> io::Result<()> {
    let info = FILE_DISPOSITION_INFO { DeleteFile: true };
    unsafe {
        SetFileInformationByHandle(
            HANDLE(file.as_raw_handle()),
            FileDispositionInfo,
            (&raw const info).cast(),
            size_of::<FILE_DISPOSITION_INFO>() as u32,
        )
    }
    .map_err(os_error)
}

#[cfg(test)]
mod tests {
    use super::*;

    const VAULT: &str = r"\\?\UNC\cryptomator-vault\id\vault\Notes";

    fn holding(unreachable: &'static [&'static str]) -> impl Fn(&Path) -> io::Result<String> {
        move |path| {
            let path = path.to_string_lossy().into_owned();
            match unreachable.contains(&path.as_str()) {
                true => Err(io::Error::from_raw_os_error(53)),
                false => Ok(path),
            }
        }
    }

    #[test]
    fn an_unreachable_share_root_is_skipped() {
        let held = hold_from_top(
            Path::new(VAULT),
            holding(&[r"\\?\UNC\cryptomator-vault\id\"]),
        );
        assert_eq!(
            held.unwrap(),
            [r"\\?\UNC\cryptomator-vault\id\vault", VAULT]
        );
    }

    #[test]
    fn an_unreachable_folder_below_a_held_one_fails() {
        let held = hold_from_top(
            Path::new(VAULT),
            holding(&[r"\\?\UNC\cryptomator-vault\id\vault"]),
        );
        assert!(held.is_err());
    }

    #[test]
    fn an_unreachable_folder_itself_fails() {
        let held = hold_from_top(
            Path::new(VAULT),
            holding(&[
                r"\\?\UNC\cryptomator-vault\id\",
                r"\\?\UNC\cryptomator-vault\id\vault",
                VAULT,
            ]),
        );
        assert!(held.is_err());
    }
}
