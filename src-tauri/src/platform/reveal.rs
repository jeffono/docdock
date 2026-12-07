//! Selects a validated filesystem item in its parent folder through the shell.
use super::external::{in_apartment, reject_shell_namespace, shell_path};
use crate::error::Error;
use std::{io, path::Path};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{
    Common::ITEMIDLIST, ILFindLastID, SHOpenFolderAndSelectItems, SHParseDisplayName,
};
use windows::core::HSTRING;

struct Pidl(*mut ITEMIDLIST);
impl Drop for Pidl {
    fn drop(&mut self) {
        unsafe { CoTaskMemFree(Some(self.0.cast())) };
    }
}
fn parse(path: &Path) -> io::Result<Pidl> {
    let path = HSTRING::from(shell_path(path));
    let mut pidl = Pidl(std::ptr::null_mut());
    unsafe { SHParseDisplayName(&path, None, &mut pidl.0, 0, None) }.map_err(io::Error::other)?;
    Ok(pidl)
}

/// Called from an asynchronous command. COM gets a fresh apartment of its own rather than
/// borrowing the runtime worker's apartment. PIDLs keep commas and Unicode as path characters.
pub fn reveal(path: &Path) -> Result<(), Error> {
    reject_shell_namespace(path)?;
    if select_in_folder(path).is_ok() {
        return Ok(());
    }
    // Some file systems, such as a Cryptomator vault on WinFsp, give the shell's parser a file it
    // refuses ("Parameter is incorrect") while Explorer itself still opens it. Quoted, the path's
    // commas stay part of it. Explorer answers 1 even when it succeeds, so only the start counts.
    use std::os::windows::process::CommandExt;
    std::process::Command::new("explorer.exe")
        .raw_arg(format!("/select,\"{}\"", shell_path(path)))
        .spawn()
        .map(drop)
        .map_err(Error::from)
}

fn select_in_folder(path: &Path) -> io::Result<()> {
    std::thread::scope(|scope| {
        scope
            .spawn(|| {
                in_apartment(|| {
                    let parent = parse(
                        path.parent()
                            .ok_or_else(|| io::Error::other("missing parent"))?,
                    )?;
                    let item = parse(path)?;
                    let child = unsafe { ILFindLastID(item.0) };
                    unsafe { SHOpenFolderAndSelectItems(parent.0, Some(&[child.cast_const()]), 0) }
                        .map_err(io::Error::other)
                })
            })
            .join()
    })
    .unwrap_or_else(|_| Err(io::Error::other("revealing in File Explorer panicked")))
}

#[cfg(test)]
mod tests {
    use super::*;
    // Catches "Parameter is incorrect" (0x80070057) for a folder below another: its path is joined
    // with `/`, which the shell's parser refuses.
    #[test]
    fn the_shell_parses_a_path_joined_with_forward_slashes() {
        let path = Path::new(r"\\?\C:\Windows").join("System32/drivers");
        assert!(in_apartment(|| parse(&path).map(|_| ())).is_ok());
    }
}
