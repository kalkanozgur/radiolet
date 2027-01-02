//! The Windows app's station list code, for the web page. No bindings crate: one call takes
//! NUL-separated fields and answers the same way.

#[allow(dead_code)] // Its file functions are for Windows.
#[path = "../../../software/src/stations.rs"]
mod stations;

use stations::{Change, Station};

const DEFAULTS: u32 = 0;
const PARSE: u32 = 1;
const ADD: u32 = 2;
const REPLACE: u32 = 3;
const REMOVE: u32 = 4;
const UP: u32 = 5;
const DOWN: u32 = 6;
const IS_NAME: u32 = 7;
const GROUPS: u32 = 8;
const MOVE: u32 = 9;
const RENAME_GROUP: u32 = 10;
const WITHOUT_GROUP: u32 = 11;
const MOVE_GROUP: u32 = 12;

/// None when the change cannot be made: bad input, an address twice, a line no longer there.
fn run(op: u32, input: &str) -> Option<String> {
    let mut fields = input.split('\0');
    let mut next = || fields.next().unwrap_or_default();
    match op {
        DEFAULTS => Some(stations::DEFAULTS.into()),
        PARSE => {
            let all = stations::parse(next());
            let pairs: Vec<_> = all.into_iter().flat_map(|s| [s.name, s.url]).collect();
            Some(pairs.join("\0"))
        }
        ADD => {
            let text = next();
            let station = Station::from_input(next(), next())?;
            stations::added(text, &station, next())
        }
        // The names of the groups with how many stations each has, in the order of PARSE.
        GROUPS => {
            let all = stations::grouped(next()).into_iter();
            let pairs: Vec<_> = all
                .flat_map(|g| [g.name, g.stations.len().to_string()])
                .collect();
            Some(pairs.join("\0"))
        }
        RENAME_GROUP => stations::renamed_group(next(), next(), next()),
        WITHOUT_GROUP => Some(stations::without_group(next(), next())),
        MOVE_GROUP => {
            let (text, group) = (next(), next());
            match next() {
                "up" => stations::moved_group(text, group, true),
                "down" => stations::moved_group(text, group, false),
                _ => None,
            }
        }
        REPLACE | REMOVE | UP | DOWN | MOVE => {
            let text = next();
            let (name, url) = (next().into(), next().into());
            let old = Station { name, url };
            let new;
            let change = match op {
                REPLACE => {
                    new = Station::from_input(next(), next())?;
                    Change::Replace(&new)
                }
                REMOVE => Change::Remove,
                UP => Change::Up,
                MOVE => Change::Move(next()),
                _ => Change::Down,
            };
            stations::edit_text(text, &old, change)
        }
        IS_NAME => Some(if stations::is_name(next(), next()) {
            "1".into()
        } else {
            String::new()
        }),
        _ => None,
    }
}

/// Room for the page to write a request into; `call` takes it back.
#[unsafe(no_mangle)]
pub extern "C" fn alloc(len: usize) -> *mut u8 {
    Box::into_raw(vec![0_u8; len].into_boxed_slice()).cast()
}

/// The answer's address in the high half and length in the low one; 0 for none. The page
/// gives the answer back with `release`.
///
/// # Safety
/// `ptr` and `len` must be what `alloc` returned and was asked for.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn call(op: u32, ptr: *mut u8, len: usize) -> u64 {
    // SAFETY: the caller hands over the box `alloc` made.
    let input = unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(ptr, len)) };
    let Some(answer) = run(op, &String::from_utf8_lossy(&input)) else {
        return 0;
    };
    let answer = Box::into_raw(answer.into_bytes().into_boxed_slice());
    ((answer.cast::<u8>() as usize as u64) << 32) | answer.len() as u64
}

/// # Safety
/// `ptr` and `len` must describe an answer of `call`, given back once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn release(ptr: *mut u8, len: usize) {
    // SAFETY: the box `call` leaked.
    drop(unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(ptr, len)) });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests() {
        let text = run(ADD, "# a\n\0A\0http://a").unwrap();
        assert_eq!(text, "# a\nA | http://a\n");
        assert_eq!(run(ADD, &format!("{text}\0B\0http://a")), None);
        assert_eq!(run(PARSE, &text).unwrap(), "A\0http://a");
        let renamed = run(REPLACE, &format!("{text}\0A\0http://a\0B\0http://b"));
        assert_eq!(renamed.unwrap(), "# a\nB | http://b\n");
        assert_eq!(
            run(REMOVE, &format!("{text}\0A\0http://a")).unwrap(),
            "# a\n"
        );
        assert_eq!(run(IS_NAME, "SÜPER FM\0Süper FM").unwrap(), "1");
        let text = run(MOVE, &format!("{text}\0A\0http://a\0Gece")).unwrap();
        assert_eq!(text, "# a\n# @group: Gece\nA | http://a\n");
        assert_eq!(run(GROUPS, &text).unwrap(), "\00\0Gece\01");
        assert_eq!(run(RENAME_GROUP, &format!("{text}\0gece\0 ")), None);
        assert_eq!(
            run(WITHOUT_GROUP, &format!("{text}\0gece")).unwrap(),
            "# a\nA | http://a\n"
        );
        assert_eq!(run(99, ""), None);
    }
}
