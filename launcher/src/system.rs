//! What only Windows can do: read shortcuts, find icons, start programs.

use crate::library::{self, Found, Program, Shortcut};
use eframe::egui::ColorImage;
use std::{
    ffi::{OsStr, OsString},
    mem::size_of,
    os::windows::{ffi::OsStringExt, fs::MetadataExt},
    path::{Path, PathBuf},
};
use windows::{
    Win32::{
        Foundation::{ERROR_ALREADY_EXISTS, ERROR_CANCELLED, GetLastError, SIZE},
        Graphics::Gdi::{BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDIBits, GetObjectW, HBITMAP},
        Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES,
        System::{
            Com::{CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoCreateInstance, CoInitializeEx, CoTaskMemFree, IPersistFile, STGM_READ},
            Threading::CreateMutexW,
        },
        UI::{
            Shell::{
                Common::ITEMIDLIST, FOLDERID_CommonPrograms, FOLDERID_Desktop, FOLDERID_Downloads, FOLDERID_Programs, FOLDERID_PublicDesktop, FOLDERID_RoamingAppData, FOLDERID_Windows, IShellItemImageFactory, IShellLinkW,
                KF_FLAG_DEFAULT, SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SHCreateItemFromParsingName, SHELLEXECUTEINFOW, SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON, SHGetFileInfoW, SHGetKnownFolderPath, SHOpenFolderAndSelectItems,
                SHParseDisplayName, SIIGBF_ICONONLY, SIIGBF_SCALEUP, ShellExecuteExW, ShellLink,
            },
            WindowsAndMessaging::{DestroyIcon, FindWindowW, GetIconInfo, HICON, ICONINFO, SW_RESTORE, SW_SHOWNORMAL, SetForegroundWindow, ShowWindow},
        },
    },
    core::{GUID, HSTRING, Interface, PCWSTR, w},
};

/// The size asked for icons, in pixels: twice the one on screen, for sharp screens.
const ICON: i32 = 96;

/// Every thread that reads shortcuts, finds icons or starts programs needs this first.
pub fn prepare_thread() {
    let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) };
}

/// False when the launcher is already open, which is then brought to the front.
pub fn is_first(title: &str) -> bool {
    unsafe {
        // Kept until the launcher closes.
        let mutex = CreateMutexW(None, false, w!("Local\\Lanceur-ouvert"));
        if mutex.is_err() || GetLastError() != ERROR_ALREADY_EXISTS {
            return true;
        }
        if let Ok(window) = FindWindowW(None, &HSTRING::from(title)) {
            let _ = ShowWindow(window, SW_RESTORE);
            let _ = SetForegroundWindow(window);
        }
        false
    }
}

fn known_folder(id: &GUID) -> Option<PathBuf> {
    unsafe {
        let path = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
        let folder = PathBuf::from(OsString::from_wide(path.as_wide()));
        CoTaskMemFree(Some(path.0 as *const _));
        Some(folder)
    }
}

/// The folder where the launcher keeps its file.
pub fn data_folder() -> Option<PathBuf> {
    Some(known_folder(&FOLDERID_RoamingAppData)?.join("Lanceur"))
}

pub fn windows_folder() -> PathBuf {
    known_folder(&FOLDERID_Windows).unwrap_or_else(|| "C:\\Windows".into())
}

/// Always searched. The Start menu comes first, as it has the best names.
fn usual_folders() -> Vec<PathBuf> {
    [FOLDERID_Programs, FOLDERID_CommonPrograms, FOLDERID_Desktop, FOLDERID_PublicDesktop, FOLDERID_Downloads].iter().filter_map(known_folder).collect()
}

/// Looks everywhere, and tells what is known so far after each folder, until `tell` returns false.
/// Also tells which folders and programs are not there, such as those of a drive that was unplugged.
pub fn scan(folders: &[PathBuf], added: &[PathBuf], mut tell: impl FnMut(&Found) -> bool) -> Vec<PathBuf> {
    let windows = windows_folder();
    let (mut found, mut missing) = (Found::default(), Vec::new());
    let add = |found: &mut Found, path: &Path| {
        if let Some(program) = Program::read(path, &windows, shortcut) {
            found.add(program);
        }
    };
    for folder in usual_folders().iter().chain(folders) {
        if !folder.is_dir() {
            missing.push(folder.clone());
            continue;
        }
        library::walk(folder, &windows, &mut |path| add(&mut found, path));
        if !tell(&found) {
            return missing;
        }
    }
    for path in added {
        if path.exists() { add(&mut found, path) } else { missing.push(path.clone()) }
    }
    tell(&found);
    missing
}

pub fn read(path: &Path) -> Option<Program> {
    Program::read(path, &windows_folder(), shortcut)
}

fn shortcut(path: &Path) -> Option<Shortcut> {
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        link.cast::<IPersistFile>().ok()?.Load(&HSTRING::from(path), STGM_READ).ok()?;
        let (mut target, mut arguments) = ([0; 1024], [0; 2048]);
        link.GetPath(&mut target, std::ptr::null_mut(), 0).ok()?;
        link.GetArguments(&mut arguments).ok()?;
        Some(Shortcut { target: text(&target).into(), arguments: text(&arguments).to_string_lossy().into() })
    }
}

fn text(buffer: &[u16]) -> OsString {
    OsString::from_wide(buffer.split(|&unit| unit == 0).next().unwrap_or_default())
}

/// Starts a program as a double click would, with the same warnings from Windows.
pub fn launch(program: &Program, as_administrator: bool) -> Result<(), String> {
    let file = HSTRING::from(program.open.as_path());
    // Many programs look for their files in the folder they start in. A shortcut says its own.
    let is_program = program.target.as_ref() == Some(&program.open);
    let folder = HSTRING::from(program.open.parent().filter(|_| is_program).map(Path::as_os_str).unwrap_or(OsStr::new("")));
    let mut order = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
        lpVerb: if as_administrator { w!("runas") } else { PCWSTR::null() },
        lpFile: PCWSTR(file.as_ptr()),
        lpDirectory: if is_program { PCWSTR(folder.as_ptr()) } else { PCWSTR::null() },
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    match unsafe { ShellExecuteExW(&mut order) } {
        // The user said no to Windows.
        Err(error) if error.code() == ERROR_CANCELLED.to_hresult() => Err(String::new()),
        result => result.map_err(|error| error.message().trim().to_string()),
    }
}

/// Opens the folder of a program, with the program selected.
pub fn reveal(path: &Path) -> Result<(), String> {
    unsafe {
        let mut item: *mut ITEMIDLIST = std::ptr::null_mut();
        let result = SHParseDisplayName(&HSTRING::from(path), None, &mut item, 0, None).and_then(|()| SHOpenFolderAndSelectItems(item, None, 0));
        CoTaskMemFree(Some(item as *const _));
        result.map_err(|error| error.message().trim().to_string())
    }
}

/// The icon of a program. A shortcut can have its own, which then wins.
pub fn icon(program: &Program) -> Option<ColorImage> {
    let target = program.target.as_ref().unwrap_or(&program.open);
    unsafe { readable(&program.open).and_then(|path| sharp_icon(&path)).or_else(|| small_icon(&readable(target)?)) }
}

/// None for a file whose icon cannot be read.
fn readable(path: &Path) -> Option<HSTRING> {
    // Looking into a file that is only in OneDrive would download it.
    const ONLY_ONLINE: u32 = 0x0040_0000 | 0x0004_0000 | 0x1000;
    (path.metadata().ok()?.file_attributes() & ONLY_ONLINE == 0).then(|| HSTRING::from(path))
}

unsafe fn sharp_icon(path: &HSTRING) -> Option<ColorImage> {
    unsafe {
        let item: IShellItemImageFactory = SHCreateItemFromParsingName(path, None).ok()?;
        let bitmap = item.GetImage(SIZE { cx: ICON, cy: ICON }, SIIGBF_ICONONLY | SIIGBF_SCALEUP).ok()?;
        let image = pixels(bitmap);
        let _ = DeleteObject(bitmap.into());
        // Some give an empty dot rather than an error.
        let (size, mut pixels) = image.filter(|(size, _)| size[0] >= 16)?;
        if pixels.iter().all(|pixel| pixel[3] == 0) {
            pixels.iter_mut().for_each(|pixel| pixel[3] = 255);
        }
        Some(ColorImage::from_rgba_premultiplied(size, pixels.as_flattened()))
    }
}

/// 32 pixels wide, for when there is nothing better.
unsafe fn small_icon(path: &HSTRING) -> Option<ColorImage> {
    unsafe {
        let mut info = SHFILEINFOW::default();
        if SHGetFileInfoW(path, FILE_FLAGS_AND_ATTRIBUTES(0), Some(&mut info), size_of::<SHFILEINFOW>() as u32, SHGFI_ICON | SHGFI_LARGEICON) == 0 || info.hIcon.is_invalid() {
            return None;
        }
        let image = icon_pixels(info.hIcon);
        let _ = DestroyIcon(info.hIcon);
        image
    }
}

unsafe fn icon_pixels(icon: HICON) -> Option<ColorImage> {
    unsafe {
        let mut parts = ICONINFO::default();
        GetIconInfo(icon, &mut parts).ok()?;
        let (colour, mask) = (pixels(parts.hbmColor), pixels(parts.hbmMask));
        let _ = DeleteObject(parts.hbmColor.into());
        let _ = DeleteObject(parts.hbmMask.into());
        let (size, mut pixels) = colour?;
        // Old icons say what is see-through in a second picture, where it is white.
        if pixels.iter().all(|pixel| pixel[3] == 0) {
            let (_, mask) = mask?;
            pixels.iter_mut().zip(mask).for_each(|(pixel, mask)| pixel[3] = 255 - mask[0]);
        }
        Some(ColorImage::from_rgba_unmultiplied(size, pixels.as_flattened()))
    }
}

/// The size of a picture and its pixels: red, green, blue and alpha.
unsafe fn pixels(bitmap: HBITMAP) -> Option<([usize; 2], Vec<[u8; 4]>)> {
    unsafe {
        let mut about = BITMAP::default();
        if GetObjectW(bitmap.into(), size_of::<BITMAP>() as i32, Some(&mut about as *mut _ as *mut _)) == 0 {
            return None;
        }
        let (width, height) = (about.bmWidth, about.bmHeight.abs());
        let mut pixels = vec![[0; 4]; width as usize * height as usize];
        // A negative height asks for the top line first.
        let header = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: width, biHeight: -height, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() };
        let mut info = BITMAPINFO { bmiHeader: header, ..Default::default() };
        let screen = CreateCompatibleDC(None);
        let lines = GetDIBits(screen, bitmap, 0, height as u32, Some(pixels.as_mut_ptr() as *mut _), &mut info, DIB_RGB_COLORS);
        let _ = DeleteDC(screen);
        pixels.iter_mut().for_each(|pixel| pixel.swap(0, 2));
        (lines == height).then_some(([width as usize, height as usize], pixels))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain_program(path: PathBuf) -> Program {
        Program { key: String::new(), name: String::new(), target: Some(path.clone()), open: path, kind: library::Kind::Program }
    }

    #[test]
    fn reads_a_real_shortcut() {
        prepare_thread();
        let notepad = windows_folder().join("system32\\notepad.exe");
        let path = std::env::temp_dir().join(format!("Éditeur {}.lnk", std::process::id()));
        unsafe {
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).unwrap();
            link.SetPath(&HSTRING::from(notepad.as_path())).unwrap();
            link.SetArguments(w!("/A test.txt")).unwrap();
            link.cast::<IPersistFile>().unwrap().Save(&HSTRING::from(path.as_path()), true).unwrap();
        }
        let program = read(&path).unwrap();
        let (own, target) = (icon(&program), icon(&plain_program(notepad.clone())));
        std::fs::remove_file(&path).unwrap();
        assert!(program.name.starts_with("Éditeur"));
        assert_eq!(program.target.unwrap().to_string_lossy().to_lowercase(), notepad.to_string_lossy().to_lowercase());
        assert!(program.key.ends_with("notepad.exe|/A test.txt"));
        assert_eq!(program.kind, library::Kind::Windows);
        assert!(own.is_some() && own == target, "the shortcut does not look like its program");
    }

    #[test]
    fn finds_an_icon() {
        prepare_thread();
        let image = icon(&plain_program(windows_folder().join("system32\\notepad.exe"))).unwrap();
        let [width, height] = image.resolution();
        assert!(width >= 32 && width == height, "{width} x {height}");
        assert!(image.pixels().iter().any(|pixel| pixel.a() == 255) && image.pixels().iter().any(|pixel| pixel.a() == 0), "the icon has no shape");
        assert!(icon(&plain_program("C:\\rien.exe".into())).is_none());
    }

    #[test]
    fn starts_programs() {
        prepare_thread();
        assert_eq!(launch(&plain_program(windows_folder().join("system32\\whoami.exe")), false), Ok(()));
        assert!(!launch(&plain_program("C:\\rien.exe".into()), false).unwrap_err().is_empty());
    }

    #[test]
    fn scans() {
        prepare_thread();
        let gone = PathBuf::from("Q:\\jeux");
        let mut calls = 0;
        let missing = scan(std::slice::from_ref(&gone), &[], |_| { calls += 1; true });
        assert!(missing.contains(&gone));
        assert!(calls > 0 && data_folder().is_some());
    }
}
