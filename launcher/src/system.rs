//! What only Windows can do: read shortcuts, find icons, start programs.

use crate::{
    library::{self, Found, Program, Shortcut},
    picture::Picture,
    stores,
};
use image::imageops::FilterType;
use std::{
    ffi::{OsStr, OsString},
    mem::size_of,
    os::windows::{ffi::OsStringExt, fs::MetadataExt},
    path::{Path, PathBuf},
};
use windows::{
    Win32::{
        Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, ERROR_CANCELLED, GetLastError, HANDLE},
        Graphics::Gdi::{BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDIBits, GetObjectW, HBITMAP},
        Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES,
        System::{
            Com::{CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoCreateInstance, CoInitializeEx, CoTaskMemFree, IPersistFile, STGM_READ},
            Registry::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW},
            SystemInformation::GetLocalTime,
            Threading::{CreateMutexW, INFINITE, WaitForSingleObject},
        },
        UI::{
            Controls::{IImageList, ILD_TRANSPARENT},
            Shell::{
                Common::ITEMIDLIST, FOLDERID_CommonPrograms, FOLDERID_Desktop, FOLDERID_Downloads, FOLDERID_ProgramData, FOLDERID_Programs, FOLDERID_PublicDesktop, FOLDERID_RoamingAppData, FOLDERID_Windows, IShellLinkW,
                KF_FLAG_DEFAULT, SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON, SHGFI_SYSICONINDEX, SHGetFileInfoW, SHGetImageList, SHGetKnownFolderPath, SHIL_JUMBO, SHOpenFolderAndSelectItems,
                SHParseDisplayName, ShellExecuteExW, ShellLink,
            },
            WindowsAndMessaging::{DestroyIcon, FindWindowW, GetIconInfo, HICON, ICONINFO, SW_RESTORE, SW_SHOWNORMAL, SetForegroundWindow, ShowWindow},
        },
    },
    core::{GUID, HSTRING, Interface, PCWSTR, w},
};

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

/// Where Steam is, if it is installed.
fn steam_folder() -> Option<PathBuf> {
    let read = |root, place, name| unsafe {
        let (mut text, mut size) = ([0u16; 1024], 2048u32);
        RegGetValueW(root, place, name, RRF_RT_REG_SZ, None, Some(text.as_mut_ptr() as *mut _), Some(&mut size)).ok().ok()?;
        Some(PathBuf::from(self::text(&text)))
    };
    read(HKEY_CURRENT_USER, w!("Software\\Valve\\Steam"), w!("SteamPath")).or_else(|| read(HKEY_LOCAL_MACHINE, w!("SOFTWARE\\WOW6432Node\\Valve\\Steam"), w!("InstallPath")))
}

/// The hour and the minutes of the clock.
pub fn clock() -> (u16, u16) {
    let now = unsafe { GetLocalTime() };
    (now.wHour, now.wMinute)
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
    let steam = steam_folder().map(|folder| stores::steam(&folder)).unwrap_or_default();
    let epic = known_folder(&FOLDERID_ProgramData).map(|folder| stores::epic(&folder.join("Epic\\EpicGamesLauncher\\Data\\Manifests"))).unwrap_or_default();
    steam.into_iter().chain(epic).for_each(|(game, folder)| found.add_game(game, &folder));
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

/// A program that was just started.
pub struct Running(HANDLE);

impl Running {
    /// Comes back when the program is closed.
    pub fn wait(self) {
        unsafe {
            WaitForSingleObject(self.0, INFINITE);
            let _ = CloseHandle(self.0);
        }
    }
}

/// Starts a program as a double click would, with the same warnings from Windows.
/// Windows does not tell what a link or a program that was already open started: this is then None.
pub fn launch(program: &Program, as_administrator: bool) -> Result<Option<Running>, String> {
    let file = HSTRING::from(program.open.as_path());
    // Many programs look for their files in the folder they start in. A shortcut says its own.
    let is_program = program.target.as_ref() == Some(&program.open);
    let folder = HSTRING::from(program.open.parent().filter(|_| is_program).map(Path::as_os_str).unwrap_or(OsStr::new("")));
    let mut order = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI | SEE_MASK_NOCLOSEPROCESS,
        lpVerb: if as_administrator { w!("runas") } else { PCWSTR::null() },
        lpFile: PCWSTR(file.as_ptr()),
        lpDirectory: if is_program { PCWSTR(folder.as_ptr()) } else { PCWSTR::null() },
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    match unsafe { ShellExecuteExW(&mut order) } {
        // The user said no to Windows.
        Err(error) if error.code() == ERROR_CANCELLED.to_hresult() => Err(String::new()),
        Err(error) => Err(error.message().trim().to_string()),
        Ok(()) => Ok((!order.hProcess.is_invalid()).then_some(Running(order.hProcess))),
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
pub fn icon(program: &Program) -> Option<Picture> {
    let target = program.target.as_ref().unwrap_or(&program.open);
    unsafe { readable(&program.open).and_then(|path| large_icon(&path)).or_else(|| small_icon(&readable(target)?)) }
}

/// A picture in a file, cut and made small to fill a size, or to fit in it.
pub fn picture(path: &Path, (width, height): (u32, u32), fill: bool) -> Option<Picture> {
    readable(path)?;
    let picture = image::ImageReader::open(path).ok()?.with_guessed_format().ok()?.decode().ok()?;
    let picture = if fill {
        picture.resize_to_fill(width, height, FilterType::Triangle)
    } else if picture.width() > width || picture.height() > height {
        picture.resize(width, height, FilterType::Triangle)
    } else {
        picture
    };
    let picture = picture.to_rgba8();
    Some(Picture { width: picture.width() as usize, height: picture.height() as usize, pixels: picture.pixels().map(|pixel| pixel.0).collect() })
}

/// None for a file whose icon cannot be read.
fn readable(path: &Path) -> Option<HSTRING> {
    // Looking into a file that is only in OneDrive would download it.
    const ONLY_ONLINE: u32 = 0x0040_0000 | 0x0004_0000 | 0x1000;
    (path.metadata().ok()?.file_attributes() & ONLY_ONLINE == 0).then(|| HSTRING::from(path))
}

/// Up to 256 pixels wide, from the pictures that Windows keeps for its own windows.
unsafe fn large_icon(path: &HSTRING) -> Option<Picture> {
    unsafe {
        let mut info = SHFILEINFOW::default();
        if SHGetFileInfoW(path, FILE_FLAGS_AND_ATTRIBUTES(0), Some(&mut info), size_of::<SHFILEINFOW>() as u32, SHGFI_SYSICONINDEX) == 0 {
            return None;
        }
        let list: IImageList = SHGetImageList(SHIL_JUMBO as i32).ok()?;
        let icon = list.GetIcon(info.iIcon, ILD_TRANSPARENT.0).ok()?;
        let image = icon_pixels(icon);
        let _ = DestroyIcon(icon);
        image?.tidy()
    }
}

/// 32 pixels wide, for when there is nothing better.
unsafe fn small_icon(path: &HSTRING) -> Option<Picture> {
    unsafe {
        let mut info = SHFILEINFOW::default();
        if SHGetFileInfoW(path, FILE_FLAGS_AND_ATTRIBUTES(0), Some(&mut info), size_of::<SHFILEINFOW>() as u32, SHGFI_ICON | SHGFI_LARGEICON) == 0 || info.hIcon.is_invalid() {
            return None;
        }
        let image = icon_pixels(info.hIcon);
        let _ = DestroyIcon(info.hIcon);
        image?.tidy()
    }
}

unsafe fn icon_pixels(icon: HICON) -> Option<Picture> {
    unsafe {
        let mut parts = ICONINFO::default();
        GetIconInfo(icon, &mut parts).ok()?;
        let (colour, mask) = (pixels(parts.hbmColor), pixels(parts.hbmMask));
        let _ = DeleteObject(parts.hbmColor.into());
        let _ = DeleteObject(parts.hbmMask.into());
        let ([width, height], mut pixels) = colour?;
        // Old icons say what is see-through in a second picture, where it is white.
        if pixels.iter().all(|pixel| pixel[3] == 0) {
            let (_, mask) = mask?;
            pixels.iter_mut().zip(mask).for_each(|(pixel, mask)| pixel[3] = 255 - mask[0]);
        }
        Some(Picture { width, height, pixels })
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
        Program { key: String::new(), name: String::new(), target: Some(path.clone()), open: path, ..Default::default() }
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
        assert!(image.width >= 32 && image.width == image.height, "{} x {}", image.width, image.height);
        assert!(image.pixels.iter().any(|pixel| pixel[3] == 255) && image.pixels.iter().any(|pixel| pixel[3] == 0), "the icon has no shape");
        assert!(icon(&plain_program("C:\\rien.exe".into())).is_none());
    }

    #[test]
    fn starts_programs() {
        prepare_thread();
        launch(&plain_program(windows_folder().join("system32\\whoami.exe")), false).unwrap().expect("it can be followed").wait();
        assert!(launch(&plain_program("C:\\rien.exe".into()), false).is_err_and(|error| !error.is_empty()));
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
