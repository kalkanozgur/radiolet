//! Windows 11 puts a new tray icon in the hidden list. There is no call to ask for a place beside
//! the clock, only the value Windows itself writes when the icon is dragged there. It is written
//! only while Windows has none: an icon the user has put away stays away.
use std::{thread, time::Duration};
use windows::{
    Win32::System::Registry::*,
    core::{HSTRING, PCWSTR, PWSTR, w},
};

const KEY: PCWSTR = w!("Control Panel\\NotifyIconSettings");

/// Whether `listed`, as Windows notes it, is `exe`. Under the program folders Windows writes the
/// folder's GUID in braces instead of the folder.
fn same_file(listed: &str, exe: &str) -> bool {
    let (listed, exe) = (listed.to_lowercase(), exe.to_lowercase());
    match listed.split_once('}') {
        Some((guid, rest)) if guid.starts_with('{') => exe.ends_with(rest),
        _ => listed == exe,
    }
}

fn string(key: &HSTRING, name: PCWSTR) -> Option<String> {
    let mut buf = [0u16; 520];
    let mut size = size_of_val(&buf) as u32;
    // SAFETY: the buffer is a local and `size` is its length in bytes.
    let status = unsafe {
        let out = Some(buf.as_mut_ptr().cast());
        RegGetValueW(
            HKEY_CURRENT_USER,
            key,
            name,
            RRF_RT_REG_SZ,
            None,
            out,
            Some(&mut size),
        )
    };
    let len = (size as usize / 2).saturating_sub(1);
    status
        .is_ok()
        .then(|| String::from_utf16_lossy(&buf[..len]))
}

/// The names of the icons Windows knows.
fn icons() -> Vec<String> {
    let mut root = HKEY::default();
    let mut names = Vec::new();
    // SAFETY: the key is closed below; the name buffer is a local with its length.
    unsafe {
        if RegOpenKeyExW(HKEY_CURRENT_USER, KEY, None, KEY_READ, &mut root).is_err() {
            return names;
        }
        for index in 0.. {
            let mut name = [0u16; 64];
            let mut len = name.len() as u32;
            let out = Some(PWSTR(name.as_mut_ptr()));
            if RegEnumKeyExW(root, index, out, &mut len, None, None, None, None).is_err() {
                break;
            }
            names.push(String::from_utf16_lossy(&name[..len as usize]));
        }
        let _ = RegCloseKey(root);
    }
    names
}

/// True once Windows has an entry for this file, whether or not anything had to be written.
fn promote(exe: &str) -> bool {
    let mut found = false;
    for name in icons() {
        let key = HSTRING::from(format!("Control Panel\\NotifyIconSettings\\{name}"));
        if !string(&key, w!("ExecutablePath")).is_some_and(|p| same_file(&p, exe)) {
            continue;
        }
        found = true;
        // SAFETY: plain queries and a 4-byte local as the data.
        unsafe {
            let chosen = RegGetValueW(
                HKEY_CURRENT_USER,
                &key,
                w!("IsPromoted"),
                RRF_RT_REG_DWORD,
                None,
                None,
                None,
            );
            if chosen.is_err() {
                let on = 1u32;
                let data = Some((&raw const on).cast());
                let _ = RegSetKeyValueW(
                    HKEY_CURRENT_USER,
                    &key,
                    w!("IsPromoted"),
                    REG_DWORD.0,
                    data,
                    4,
                );
            }
        }
    }
    found
}

/// Call once the icon is in the tray. Windows notes a new one a moment later.
pub fn show_beside_clock() {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let exe = exe.to_string_lossy().into_owned();
    thread::spawn(move || {
        for _ in 0..10 {
            thread::sleep(Duration::from_secs(1));
            if promote(&exe) {
                break;
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_its_own_entry() {
        assert!(same_file(r"C:\A\Radiolet.exe", r"c:\a\radiolet.exe"));
        let listed = r"{6D809377-6AF0-444B-8957-A3773F02200E}\Radiolet\radiolet.exe";
        assert!(same_file(listed, r"C:\Program Files\Radiolet\radiolet.exe"));
        assert!(!same_file(r"C:\A\radiolet.exe", r"C:\B\radiolet.exe"));
    }
}
