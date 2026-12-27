//! What is shared as a picture, the way a chat shows a link (ADR-0010): the same card as
//! `ShareCard.kt` and `card.js`, put on the clipboard together with the words.
use crate::{logos, panel};
use std::{path::PathBuf, ptr::null_mut};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::{DataExchange::*, Memory::*},
    },
    core::{HSTRING, Result, w},
};

const WIDTH: i32 = 800;
const HEIGHT: i32 = 420;
/// The clipboard's names for a picture without a file header and for text.
const CF_DIB: u32 = 8;
const CF_UNICODETEXT: u32 = 13;

fn font(size: i32, weight: i32) -> HFONT {
    // SAFETY: plain values and a static string.
    unsafe {
        CreateFontW(
            -size,
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            // The coloured edges of ClearType are for a screen.
            ANTIALIASED_QUALITY,
            0,
            w!("Segoe UI"),
        )
    }
}

/// The first letter of the station, where a card has no picture.
fn letter(dc: HDC, station: &str, mut r: RECT, color: COLORREF) {
    let first = station.trim().chars().take(1).flat_map(char::to_uppercase);
    let mut wide: Vec<u16> = first.collect::<String>().encode_utf16().collect();
    if wide.is_empty() {
        return;
    }
    let format = DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX;
    // SAFETY: `dc` is valid for the caller; the buffer and the rectangle outlive the call.
    unsafe {
        let font = font(200, 400);
        let old = SelectObject(dc, font.into());
        SetBkMode(dc, TRANSPARENT);
        SetTextColor(dc, color);
        DrawTextW(dc, &mut wide, &mut r, format);
        SelectObject(dc, old);
        let _ = DeleteObject(font.into());
    }
}

/// Writes the words on at most `most` lines and gives the height they took.
fn write(
    dc: HDC,
    s: &str,
    top: i32,
    (size, weight): (i32, i32),
    color: COLORREF,
    most: i32,
) -> i32 {
    let mut wide: Vec<u16> = s.encode_utf16().collect();
    // An empty buffer has no real address, and `DrawTextW` reads it all the same.
    if wide.is_empty() {
        return 0;
    }
    let format = DT_WORDBREAK | DT_EDITCONTROL | DT_END_ELLIPSIS | DT_NOPREFIX;
    let mut r = RECT {
        left: HEIGHT + 28,
        top,
        right: WIDTH - 28,
        bottom: HEIGHT,
    };
    // SAFETY: `dc` is valid for the caller; the buffer and the rectangles outlive the calls.
    unsafe {
        let font = font(size, weight);
        let old = SelectObject(dc, font.into());
        SetBkMode(dc, TRANSPARENT);
        SetTextColor(dc, color);
        let mut line = r;
        let height = DrawTextW(dc, &mut [b'X'.into()], &mut line, DT_CALCRECT);
        let mut all = r;
        DrawTextW(dc, &mut wide.clone(), &mut all, format | DT_CALCRECT);
        r.bottom = top + (all.bottom - top).min(height * most);
        DrawTextW(dc, &mut wide, &mut r, format);
        SelectObject(dc, old);
        let _ = DeleteObject(font.into());
    }
    r.bottom - top
}

/// "Artist - Title" heard on a station, or with no song the station alone, beside the first of
/// `pictures` that can be read.
fn paint(dc: HDC, song: &str, station: &str, pictures: &[PathBuf]) {
    let theme = panel::read_theme().0;
    let area = |right| RECT {
        right,
        bottom: HEIGHT,
        ..Default::default()
    };
    panel::fill(dc, &area(WIDTH), theme.card);
    panel::fill(dc, &area(HEIGHT), theme.hover);
    if !pictures.iter().any(|p| logos::draw_whole(dc, p, HEIGHT)) {
        letter(dc, station, area(HEIGHT), theme.accent);
    }
    let (artist, title) = match song.split_once(" - ") {
        Some(parts) => parts,
        None if song.is_empty() => ("", station),
        None => ("", song),
    };
    let mut top = 30;
    top += write(dc, title, top, (40, 700), theme.text, 3) + 10;
    if !artist.is_empty() {
        top += write(dc, artist, top, (32, 400), theme.dim, 2) + 10;
    }
    if !song.is_empty() {
        write(dc, station, top, (28, 700), theme.accent, 1);
    }
    write(dc, "RadioLet", HEIGHT - 56, (24, 400), theme.dim, 1);
}

/// The card as the clipboard wants a picture: a header, then 24 bits a pixel, the lowest row first.
fn picture(song: &str, station: &str, pictures: &[PathBuf]) -> Result<Vec<u8>> {
    // Rows end at a multiple of four bytes, as 800 pixels do.
    let size = (WIDTH * HEIGHT * 3) as usize;
    let header = BITMAPINFOHEADER {
        biSize: size_of::<BITMAPINFOHEADER>() as u32,
        biWidth: WIDTH,
        biHeight: HEIGHT,
        biPlanes: 1,
        biBitCount: 24,
        biSizeImage: size as u32,
        ..Default::default()
    };
    let info = BITMAPINFO {
        bmiHeader: header,
        ..Default::default()
    };
    let mut bits = null_mut();
    // SAFETY: the DC and the bitmap made here are released before returning; `bits` holds `size`
    // bytes as long as the bitmap lives, and the header is plain numbers.
    unsafe {
        let bitmap = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0)?;
        let dc = CreateCompatibleDC(None);
        let old = SelectObject(dc, bitmap.into());
        paint(dc, song, station, pictures);
        let _ = GdiFlush();
        let head = (&raw const header).cast::<u8>();
        let mut all = std::slice::from_raw_parts(head, size_of_val(&header)).to_vec();
        all.extend_from_slice(std::slice::from_raw_parts(bits.cast(), size));
        SelectObject(dc, old);
        let _ = DeleteDC(dc);
        let _ = DeleteObject(bitmap.into());
        Ok(all)
    }
}

/// Hands bytes to the clipboard, which has to be open.
fn put(format: u32, bytes: &[u8]) -> Result<()> {
    // SAFETY: the block is as long as what goes into it; the clipboard frees it once it has it.
    unsafe {
        let block = GlobalAlloc(GMEM_MOVEABLE, bytes.len())?;
        let at = GlobalLock(block);
        if !at.is_null() {
            at.cast::<u8>()
                .copy_from_nonoverlapping(bytes.as_ptr(), bytes.len());
            let _ = GlobalUnlock(block);
        }
        let taken = SetClipboardData(format, Some(HANDLE(block.0)));
        if taken.is_err() {
            let _ = GlobalFree(Some(block));
        }
        taken.map(|_| ())
    }
}

/// The picture for chats that take one, the words for everything else.
pub fn copy(
    hwnd: HWND,
    song: &str,
    station: &str,
    pictures: &[PathBuf],
    words: &str,
) -> Result<()> {
    let card = picture(song, station, pictures)?;
    let words: Vec<u8> = HSTRING::from(words)
        .iter()
        .chain(&[0])
        .flat_map(|c| c.to_le_bytes())
        .collect();
    // SAFETY: opened for our own window and closed again on every way out.
    unsafe {
        OpenClipboard(Some(hwnd))?;
        let done = EmptyClipboard()
            .and_then(|()| put(CF_DIB, &card))
            .and_then(|()| put(CF_UNICODETEXT, &words));
        let _ = CloseClipboard();
        done
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// With `CARD_OUT` set to a folder the cards are kept there to be looked at.
    #[test]
    fn a_card_has_its_size_and_its_words() {
        let long = "Adı satıra sığmayacak kadar uzun bir sanatçı topluluğu ve arkadaşları - Çok uzun adı olan ve üç satıra da sığmayan bir şarkı & devamı, bir de konser kaydı";
        let cover = std::env::var_os("CARD_COVER").map(PathBuf::from);
        let pictures: Vec<_> = cover.into_iter().collect();
        for (name, song, station, pictures) in [
            ("song", "Toto - Africa", "Radyo Eksen", &pictures[..]),
            ("long", long, "Uzun adlı bir istasyon daha", &[]),
            ("station", "", "İstanbul FM", &[]),
        ] {
            let card = picture(song, station, pictures).unwrap();
            assert_eq!(card.len(), 40 + 800 * 420 * 3);
            // Something is written beside the picture.
            let row = |y: usize| &card[40 + y * 2400 + 1344..40 + (y + 1) * 2400];
            assert!((200..420).any(|y| row(y).chunks(3).any(|p| p != &row(150)[..3])));
            if let Some(out) = std::env::var_os("CARD_OUT") {
                let mut file = b"BM".to_vec();
                file.extend((card.len() as u32 + 14).to_le_bytes());
                file.extend([0; 4]);
                file.extend(54u32.to_le_bytes());
                file.extend(card);
                std::fs::write(PathBuf::from(out).join(format!("{name}.bmp")), file).unwrap();
            }
        }
    }
}
