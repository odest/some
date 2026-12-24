//! What Windows' Explorer knows of the files on this computer: where music and videos are, how long
//! they are, and what they look like. It reads the formats it has a decoder for.

use std::path::{Path, PathBuf};

use image::RgbaImage;
use some_core::{Saving, Tags};
use windows::{
    Win32::{
        Foundation::{PROPERTYKEY, SIZE},
        Graphics::Gdi::{
            BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, DeleteObject, GetDC,
            GetDIBits, GetObjectW, HBITMAP, ReleaseDC,
        },
        Storage::EnhancedStorage::{
            PKEY_Media_Duration, PKEY_Music_AlbumArtist, PKEY_Music_AlbumTitle, PKEY_Music_Artist,
            PKEY_Title,
        },
        System::Com::{
            CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
            CoTaskMemFree, CoUninitialize, STGM_READ,
            StructuredStorage::{PropVariantToStringAlloc, PropVariantToUInt64},
        },
        UI::Shell::{
            DSFT_DETECT, FOLDERID_MusicLibrary, FOLDERID_VideosLibrary, IShellItem,
            IShellItemArray, IShellItemImageFactory, IShellLibrary, LFF_FORCEFILESYSTEM,
            PropertiesSystem::{GPS_DEFAULT, IPropertyStore, SHGetPropertyStoreFromParsingName},
            SHCreateItemFromParsingName, SIGDN_FILESYSPATH, SIIGBF_THUMBNAILONLY, ShellLibrary,
        },
    },
    core::{GUID, HSTRING, PWSTR, Result},
};

/// Lets this thread use the shell, which needs that said, until it is dropped.
pub struct Shell(bool);

impl Shell {
    pub fn enter() -> Self {
        // SAFETY: it only prepares this thread. Where that worked, `drop` undoes it.
        Self(unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok())
    }
}

impl Drop for Shell {
    fn drop(&mut self) {
        if self.0 {
            // SAFETY: the thread was prepared by `enter`, and what it used is gone by now.
            unsafe { CoUninitialize() };
        }
    }
}

/// The text Windows made at `text`, which is freed.
///
/// # Safety
///
/// `text` has to be a string that Windows allocated for its caller, or null.
unsafe fn taken(text: PWSTR) -> Option<String> {
    if text.is_null() {
        return None;
    }
    // SAFETY: the caller has it from Windows, which ends it with a zero.
    let copy = unsafe { text.to_string() }.ok();
    // SAFETY: nobody else has it.
    unsafe { CoTaskMemFree(Some(text.as_ptr().cast())) };
    copy
}

/// The folders in the library `id`, to which the user can add others in the Explorer.
fn library(id: &GUID) -> Result<Vec<PathBuf>> {
    // SAFETY: the shell's own objects, used on the thread they were made on.
    unsafe {
        let library: IShellLibrary = CoCreateInstance(&ShellLibrary, None, CLSCTX_INPROC_SERVER)?;
        library.LoadLibraryFromKnownFolder(id, STGM_READ.0)?;
        let folders: IShellItemArray = library.GetFolders(LFF_FORCEFILESYSTEM)?;
        let paths = (0..folders.GetCount()?).filter_map(|index| {
            let folder = folders.GetItemAt(index).ok()?;
            taken(folder.GetDisplayName(SIGDN_FILESYSPATH).ok()?)
        });
        Ok(paths.map(PathBuf::from).collect())
    }
}

/// Where the user has music and videos: the folders of Windows' two libraries for them, the user's
/// own for each, and the one for downloads. None is inside another.
pub fn media_folders() -> Vec<PathBuf> {
    let _shell = Shell::enter();
    let known = |id: &GUID, folder: Option<PathBuf>| {
        // There are none if the user deleted the library.
        let mut folders = library(id).unwrap_or_default();
        // It can be without the user's own folder, or with nothing but one that is gone. What is
        // saved goes to that folder then.
        folders.extend(folder);
        folders
    };
    let folders = [
        known(&FOLDERID_MusicLibrary, dirs::audio_dir()),
        known(&FOLDERID_VideosLibrary, dirs::video_dir()),
        dirs::download_dir().into_iter().collect(),
    ];
    outermost(folders.concat())
}

/// Where songs or videos are saved to: the folder Windows puts what is saved to their library in.
pub fn save_folder(saving: Saving) -> Option<PathBuf> {
    let (id, folder) = match saving {
        Saving::Sound => (FOLDERID_MusicLibrary, dirs::audio_dir as fn() -> _),
        Saving::Video => (FOLDERID_VideosLibrary, dirs::video_dir as _),
    };
    let _shell = Shell::enter();
    // SAFETY: the shell's own objects, used on the thread they were made on.
    let chosen = || unsafe {
        let library: IShellLibrary = CoCreateInstance(&ShellLibrary, None, CLSCTX_INPROC_SERVER)?;
        library.LoadLibraryFromKnownFolder(&id, STGM_READ.0)?;
        let folder: IShellItem = library.GetDefaultSaveFolder(DSFT_DETECT)?;
        Result::Ok(taken(folder.GetDisplayName(SIGDN_FILESYSPATH)?))
    };
    // There is none if the user deleted the library.
    chosen().ok().flatten().map(PathBuf::from).or_else(folder)
}

/// `folders` without those that are in another one of them.
fn outermost(mut folders: Vec<PathBuf>) -> Vec<PathBuf> {
    // Windows doesn't tell upper and lower case apart, and names a folder in more than one way.
    let same = |folder: &PathBuf| PathBuf::from(folder.to_string_lossy().to_lowercase());
    folders.sort_by_cached_key(same);
    folders.dedup_by(|folder, outer| same(folder).starts_with(same(outer)));
    folders
}

/// What Windows reads in the song or the video at `path`.
pub fn read_tags(path: &Path) -> Result<Tags> {
    let _shell = Shell::enter();
    // SAFETY: the path outlives the call.
    let store: IPropertyStore =
        unsafe { SHGetPropertyStoreFromParsingName(&HSTRING::from(path), None, GPS_DEFAULT) }?;
    let text = |key: &PROPERTYKEY| {
        // SAFETY: the value is Windows' own, and what is made of it is taken over.
        let text = unsafe { taken(PropVariantToStringAlloc(&store.GetValue(key).ok()?).ok()?) }?;
        let text = text.trim();
        (!text.is_empty()).then(|| text.to_owned())
    };
    // SAFETY: as above. The length is in units of 100 ns.
    let length = unsafe {
        let value = store.GetValue(&PKEY_Media_Duration);
        value.and_then(|value| PropVariantToUInt64(&value))
    };
    let length = length.map_or(0, |length| (length + 5_000_000) / 10_000_000);
    Ok(Tags {
        title: text(&PKEY_Title),
        artist: text(&PKEY_Music_Artist),
        album: text(&PKEY_Music_AlbumTitle),
        album_artist: text(&PKEY_Music_AlbumArtist),
        seconds: (length > 0).then_some(length),
        cover: false,
    })
}

/// A frame of the video at `path`, or the cover of a song, in a square of `side` pixels. Windows
/// keeps the ones it made.
pub fn thumbnail(path: &Path, side: u32) -> Result<RgbaImage> {
    let _shell = Shell::enter();
    let side = side as i32;
    // SAFETY: the path outlives the call, and the bitmap is the caller's.
    unsafe {
        let item: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(path), None)?;
        let bitmap = item.GetImage(SIZE { cx: side, cy: side }, SIIGBF_THUMBNAILONLY)?;
        let pixels = pixels(bitmap);
        let _ = DeleteObject(bitmap.into());
        pixels
    }
}

/// The pixels of `bitmap`, without what is clear in it.
///
/// # Safety
///
/// `bitmap` has to be one.
unsafe fn pixels(bitmap: HBITMAP) -> Result<RgbaImage> {
    let mut about = BITMAP::default();
    let size = size_of::<BITMAP>() as i32;
    // SAFETY: there is room for all that is asked for.
    let known = unsafe { GetObjectW(bitmap.into(), size, Some((&raw mut about).cast())) };
    let (width, height) = (about.bmWidth, about.bmHeight.abs());
    if known == 0 || width <= 0 || height <= 0 {
        return Err(windows::core::Error::from_thread());
    }
    let mut format = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            // The first row on top.
            biHeight: -height,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..BITMAPINFOHEADER::default()
        },
        ..BITMAPINFO::default()
    };
    let mut bytes = vec![0u8; width as usize * height as usize * 4];
    // SAFETY: the buffer has room for the rows in that format.
    let rows = unsafe {
        let screen = GetDC(None);
        let to = Some(bytes.as_mut_ptr().cast());
        let rows = GetDIBits(
            screen,
            bitmap,
            0,
            height as u32,
            to,
            &mut format,
            DIB_RGB_COLORS,
        );
        ReleaseDC(None, screen);
        rows
    };
    if rows != height {
        return Err(windows::core::Error::from_thread());
    }
    for pixel in bytes.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
        // Frames of videos leave it empty.
        pixel[3] = 255;
    }
    Ok(RgbaImage::from_raw(width as u32, height as u32, bytes).expect("a pixel is four bytes"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::prelude::v1::test;

    #[test]
    fn a_folder_in_another_is_looked_through_once() {
        let folders = [
            r"C:\Users\me\Music",
            r"D:\Films",
            r"C:\Users\me\Music\New",
            r"c:\users\me\music",
        ];
        let folders = outermost(folders.map(PathBuf::from).to_vec());
        assert_eq!(
            folders,
            [r"C:\Users\me\Music", r"D:\Films"].map(PathBuf::from)
        );
    }

    #[test]
    fn windows_has_folders_for_media() {
        let folders = media_folders();
        assert!(!folders.is_empty());
        assert!(folders.iter().all(|folder| folder.is_absolute()));
    }

    #[test]
    fn what_is_saved_is_found_again() {
        let folders = media_folders();
        for saved in [Saving::Sound, Saving::Video].map(save_folder) {
            let saved = saved.unwrap();
            let found = folders.iter().any(|folder| saved.starts_with(folder));
            assert!(found, "{saved:?} isn't in {folders:?}");
        }
    }
}
