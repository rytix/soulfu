// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later. See main.rs.

//! Copy/paste a private invitation only at an explicit menu action while
//! this process owns the foreground window. WinSafe is already a dependency.
use std::io;
const LIMIT:usize=128;
fn from_unicode_bytes(bytes:&[u8])->Option<String>{
    let mut words=Vec::new();
    for pair in bytes.chunks_exact(2).take(LIMIT+1){
        let n=u16::from_le_bytes(pair.try_into().ok()?);
        if n==0{return String::from_utf16(&words).ok();}
        if n>127{return None;}
        words.push(n);
    }
    None
}
fn clipboard_error()->io::Error{io::Error::other("clipboard unavailable or invalid invitation")}
#[cfg(target_os="windows")]
fn own_foreground()->io::Result<winsafe::HWND>{
    let window=winsafe::HWND::GetForegroundWindow().ok_or_else(clipboard_error)?;
    if window.GetWindowThreadProcessId().1!=std::process::id(){return Err(clipboard_error());}
    Ok(window)
}
#[cfg(target_os="windows")]
pub(super) fn copy(code:&str)->io::Result<()>{
    use winsafe::co;
    if code.is_empty()||code.len()>LIMIT||!code.is_ascii(){return Err(clipboard_error());}
    let bytes:Vec<u8>=code.encode_utf16().chain(std::iter::once(0)).flat_map(u16::to_le_bytes).collect();
    let hwnd=own_foreground()?;
    let clip=hwnd.OpenClipboard().map_err(|_|clipboard_error())?;
    clip.EmptyClipboard().map_err(|_|clipboard_error())?;
    clip.SetClipboardData(co::CF::UNICODETEXT,&bytes).map_err(|_|clipboard_error())
}
#[cfg(target_os="windows")]
pub(super) fn paste()->io::Result<String>{
    use winsafe::co;
    let hwnd=own_foreground()?;
    let clip=hwnd.OpenClipboard().map_err(|_|clipboard_error())?;
    let bytes=clip.GetClipboardData(co::CF::UNICODETEXT).map_err(|_|clipboard_error())?;
    from_unicode_bytes(&bytes).ok_or_else(clipboard_error)
}
#[cfg(not(target_os="windows"))]
pub(super) fn copy(_: &str)->io::Result<()>{Err(clipboard_error())}
#[cfg(not(target_os="windows"))]
pub(super) fn paste()->io::Result<String>{Err(clipboard_error())}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn clipboard_parsing_is_bounded_and_ascii_only(){
        let encode=|s:&str|s.encode_utf16().chain(std::iter::once(0)).flat_map(u16::to_le_bytes).collect::<Vec<_>>();
        assert_eq!(from_unicode_bytes(&encode("SF5-abc_xyz")).as_deref(),Some("SF5-abc_xyz"));
        assert!(from_unicode_bytes(&encode(&"x".repeat(LIMIT+1))).is_none());
        assert!(from_unicode_bytes(&encode("é")).is_none());
        assert!(from_unicode_bytes(&[65,0]).is_none());
        // Do not inspect or return any bytes after the terminating NUL.
        let mut data=encode("SF5-abc");data.extend([1;100]);assert_eq!(from_unicode_bytes(&data).as_deref(),Some("SF5-abc"));
    }
}
