//! Evens out how loud the stations are: each is measured once while it plays (LUFS, ITU-R
//! BS.1770) and turned down by a fixed amount from then on. Nothing is ever turned up, and the
//! sound itself is not touched. The same rules as on Android and the web; testdata/loudness.txt.
use crate::{PLAY_ID, WM_LEVEL, lock, net, post, stations};
use std::{
    f64::consts::PI,
    fs,
    mem::take,
    sync::{Mutex, atomic::Ordering::SeqCst},
    thread,
    time::Duration,
};
use windows::{
    Win32::{
        Foundation::E_FAIL,
        Media::MediaFoundation::*,
        System::{Com::*, Threading::*},
        UI::Shell::SHCreateMemStream,
    },
    core::Result,
};

/// Louder stations are turned down to this.
const TARGET: f64 = -18.0;
/// Seconds of sound after which a first value is used, and after which it is final.
const FIRST: f64 = 10.0;
const ENOUGH: f64 = 45.0;
/// Stations remembered, as many as the other platforms keep.
const MOST: usize = 500;
/// The fine adjustments offered for one station, in dB.
pub const TRIMS: [i32; 5] = [6, 3, 0, -3, -6];

/// Measured levels on their way to the UI thread: address, LUFS and seconds heard.
pub static MEASURED: Mutex<Vec<(String, f64, u32)>> = Mutex::new(Vec::new());

/// What is known about a station; not measured yet while `seconds` is 0.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Level {
    pub lufs: f64,
    pub seconds: u32,
    pub trim: i32,
}

impl Level {
    pub fn is_final(&self) -> bool {
        self.seconds >= ENOUGH as u32
    }

    /// How much to turn the station down, in dB; never above 0.
    pub fn gain(&self) -> f64 {
        let down = if self.seconds > 0 {
            TARGET - self.lufs
        } else {
            0.0
        };
        (down + self.trim as f64).min(0.0)
    }
}

/// The levels by station address, the latest last.
#[derive(Default)]
pub struct Levels(Vec<(String, Level)>);

impl Levels {
    fn parse(text: &str) -> Self {
        let line = |line: &str| {
            let mut fields = line.splitn(4, '\t');
            let lufs: f64 = fields.next()?.parse().ok()?;
            let seconds = fields.next()?.parse().ok()?;
            let trim: i32 = fields.next()?.parse().ok()?;
            let level = Level {
                lufs: Some(lufs).filter(|l| (-70.0..=10.0).contains(l))?,
                seconds,
                trim: trim.clamp(-6, 6),
            };
            Some((fields.next()?.to_owned(), level))
        };
        Self(text.lines().filter_map(line).collect())
    }

    fn text(&self) -> String {
        let line = |(url, l): &(String, Level)| {
            format!("{:.1}\t{}\t{}\t{url}\n", l.lufs, l.seconds, l.trim)
        };
        self.0.iter().map(line).collect()
    }

    pub fn load() -> Self {
        Self::parse(&fs::read_to_string(path()).unwrap_or_default())
    }

    pub fn of(&self, url: &str) -> Level {
        let found = self.0.iter().find(|(u, _)| u == url);
        found.map_or(Level::default(), |(_, level)| *level)
    }

    pub fn all(&self) -> &[(String, Level)] {
        &self.0
    }

    fn set(&mut self, url: &str, level: Level) {
        self.0.retain(|(u, _)| u != url);
        self.0.push((url.into(), level));
        let all = take(&mut self.0);
        self.replace(all);
    }

    pub fn replace(&mut self, all: Vec<(String, Level)>) {
        self.0 = all;
        let over = self.0.len().saturating_sub(MOST);
        self.0.drain(..over);
        // A lost level is measured again, so a failed write is ignored.
        let _ = fs::write(path(), self.text());
    }

    pub fn trim(&mut self, url: &str, trim: i32) {
        let old = self.of(url);
        self.set(url, Level { trim, ..old });
    }

    /// Takes over what was measured meanwhile.
    pub fn take_measured(&mut self) {
        for (url, lufs, seconds) in take(&mut *lock(&MEASURED)) {
            let Level {
                trim, seconds: old, ..
            } = self.of(&url);
            if seconds >= old {
                self.set(
                    &url,
                    Level {
                        lufs,
                        seconds,
                        trim,
                    },
                );
            }
        }
    }
}

fn path() -> std::path::PathBuf {
    stations::dir().join("loudness.txt")
}

/// What a level in dB does to the amplitude; the player's volume is one (measured 2027-01-01).
pub fn factor(db: f64) -> f64 {
    10f64.powf(db / 20.0)
}

/// Second-order filter with one state for each channel.
struct Filter {
    b: [f64; 3],
    a: [f64; 2],
    z: [[f64; 2]; 8],
}

impl Filter {
    fn new(b: [f64; 3], a: [f64; 2]) -> Self {
        let z = [[0.0; 2]; 8];
        Self { b, a, z }
    }

    fn run(&mut self, channel: usize, x: f64) -> f64 {
        let z = &mut self.z[channel];
        let y = self.b[0] * x + z[0];
        z[0] = self.b[1] * x - self.a[0] * y + z[1];
        z[1] = self.b[2] * x - self.a[1] * y;
        y
    }
}

/// Measures 16-bit sound of up to eight channels.
struct Meter {
    shelf: Filter,
    pass: Filter,
    channels: usize,
    /// Samples in a tenth of a second, those counted towards the next one, and their power.
    step: u32,
    count: u32,
    sum: f64,
    tenths: Vec<f64>,
}

impl Meter {
    fn new(rate: u32, channels: usize) -> Self {
        // The two filters of BS.1770, worked out for any sample rate.
        let (k, q) = (
            (PI * 1681.974450955533 / rate as f64).tan(),
            0.7071752369554196,
        );
        let high = 10f64.powf(3.999843853973347 / 20.0);
        let band = high.powf(0.4996667741545416);
        let a0 = 1.0 + k / q + k * k;
        let shelf = Filter::new(
            [
                (high + band * k / q + k * k) / a0,
                2.0 * (k * k - high) / a0,
                (high - band * k / q + k * k) / a0,
            ],
            [2.0 * (k * k - 1.0) / a0, (1.0 - k / q + k * k) / a0],
        );
        let (k, q) = (
            (PI * 38.13547087602444 / rate as f64).tan(),
            0.5003270373238773,
        );
        let a0 = 1.0 + k / q + k * k;
        let pass = Filter::new(
            [1.0, -2.0, 1.0],
            [2.0 * (k * k - 1.0) / a0, (1.0 - k / q + k * k) / a0],
        );
        Self {
            shelf,
            pass,
            channels,
            step: rate / 10,
            count: 0,
            sum: 0.0,
            tenths: Vec::new(),
        }
    }

    fn add(&mut self, samples: impl Iterator<Item = i16>) {
        // One channel comes out of both speakers.
        let weight = if self.channels == 1 { 2.0 } else { 1.0 };
        let mut channel = 0;
        for sample in samples {
            let x = self.shelf.run(channel, sample as f64 / 32768.0);
            let y = self.pass.run(channel, x);
            self.sum += y * y * weight;
            channel += 1;
            if channel < self.channels {
                continue;
            }
            channel = 0;
            self.count += 1;
            if self.count == self.step {
                self.tenths.push(self.sum / self.step as f64);
                (self.count, self.sum) = (0, 0.0);
            }
        }
    }

    /// None for silence.
    fn lufs(&self) -> Option<f64> {
        let level = |power: f64| -0.691 + 10.0 * power.log10();
        let mean = |all: &[f64]| all.iter().sum::<f64>() / all.len() as f64;
        let blocks: Vec<f64> = self.tenths.windows(4).map(mean).collect();
        let loud: Vec<f64> = blocks.into_iter().filter(|p| level(*p) > -70.0).collect();
        // Pauses and quiet talk between songs do not count.
        let gate = level(mean(&loud)) - 10.0;
        let counted: Vec<f64> = loud.into_iter().filter(|p| level(*p) > gate).collect();
        Some(level(mean(&counted))).filter(|l| l.is_finite())
    }
}

/// Decodes MP3, AAC or a transport stream with Windows' own decoder: LUFS and the seconds heard.
fn measure(bytes: &[u8]) -> Result<Option<(f64, u32)>> {
    // SAFETY: COM and Media Foundation are started for this thread before anything else and
    // closed after everything else; every pointer is to a local that outlives its call.
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
        let result = MFStartup(MF_VERSION, MFSTARTUP_LITE).and_then(|()| {
            let result = decode(bytes);
            let _ = MFShutdown();
            result
        });
        CoUninitialize();
        let meter = result?;
        Ok(meter
            .lufs()
            .map(|lufs| (lufs, meter.tenths.len() as u32 / 10)))
    }
}

/// # Safety
/// COM and Media Foundation must be running on this thread.
unsafe fn decode(bytes: &[u8]) -> Result<Meter> {
    // SAFETY: the caller started what these calls need; the pointers are to locals, and the
    // samples are copied out while the buffer that holds them is locked.
    unsafe {
        let stream = SHCreateMemStream(Some(bytes)).ok_or(E_FAIL)?;
        let reader =
            MFCreateSourceReaderFromByteStream(&MFCreateMFByteStreamOnStream(&stream)?, None)?;
        let first = MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32;
        let wanted = MFCreateMediaType()?;
        wanted.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
        wanted.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_PCM)?;
        wanted.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16)?;
        reader.SetCurrentMediaType(first, None, &wanted)?;
        let kind = reader.GetCurrentMediaType(first)?;
        let rate = kind.GetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND)?;
        let channels = kind.GetUINT32(&MF_MT_AUDIO_NUM_CHANNELS)?;
        if !(8000..=192_000).contains(&rate) || !(1..=8).contains(&channels) {
            return Err(E_FAIL.into());
        }
        let mut meter = Meter::new(rate, channels as usize);
        loop {
            let (mut flags, mut sample) = (0, None);
            reader.ReadSample(first, 0, None, Some(&mut flags), None, Some(&mut sample))?;
            if let Some(sample) = sample {
                let buffer = sample.ConvertToContiguousBuffer()?;
                let (mut data, mut length) = (std::ptr::null_mut(), 0);
                buffer.Lock(&mut data, None, Some(&mut length))?;
                let sound = std::slice::from_raw_parts(data, length as usize);
                meter.add(sound.as_chunks().0.iter().map(|b| i16::from_le_bytes(*b)));
                buffer.Unlock()?;
            }
            if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                return Ok(meter);
            }
        }
    }
}

/// Collects the sound of a station as it arrives and has it measured twice: soon, and for good.
pub struct Tap {
    url: String,
    hwnd: isize,
    bytes: Vec<u8>,
    seconds: f64,
    due: f64,
}

impl Tap {
    pub fn new(url: &str, hwnd: isize) -> Self {
        Self {
            url: url.into(),
            hwnd,
            bytes: Vec::new(),
            seconds: 0.0,
            due: FIRST,
        }
    }

    /// False once it has heard enough.
    pub fn add(&mut self, bytes: &[u8], seconds: f64) -> bool {
        self.bytes.extend(bytes);
        self.seconds += seconds;
        if self.seconds < self.due {
            return true;
        }
        let over = self.seconds >= ENOUGH;
        self.due = ENOUGH;
        let bytes = if over {
            take(&mut self.bytes)
        } else {
            self.bytes.clone()
        };
        let (url, hwnd) = (self.url.clone(), self.hwnd);
        // On its own thread, so the stream goes on being read.
        thread::spawn(move || {
            // SAFETY: changes only this thread.
            let _ = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL) };
            if let Ok(Some((lufs, seconds))) = measure(&bytes) {
                // The decoder may drop a piece at either end.
                let whole = over && seconds >= ENOUGH as u32 - 5;
                let seconds = if whole { ENOUGH as u32 } else { seconds };
                lock(&MEASURED).push((url, lufs, seconds.max(1)));
                post(hwnd, WM_LEVEL, 0);
            }
        });
        !over
    }
}

/// The pieces a playlist of sound names, with their seconds; or, as one without seconds, the
/// playlist it points to.
fn pieces(text: &str) -> Vec<(&str, f64)> {
    let mut seconds = 0.0;
    let mut all = Vec::new();
    if !text.contains("#EXT-X-") {
        return all; // A plain list of stations, not sound in pieces.
    }
    for line in text.lines().map(str::trim) {
        if let Some(length) = line.strip_prefix("#EXTINF:") {
            let length = length.split(',').next().unwrap_or_default();
            seconds = length.trim().parse().unwrap_or(0.0);
        } else if !line.is_empty() && !line.starts_with('#') {
            all.push((line, take(&mut seconds)));
        }
    }
    all
}

/// Windows opens these streams itself and keeps the sound, so the pieces are fetched once more
/// for measuring: 45 seconds, once for each station.
/// shortcut: sound in MP4 pieces is not measured, when a station needs it: put the `EXT-X-MAP` piece first.
pub fn listen_to_pieces(id: u32, mut tap: Tap) -> Result<()> {
    let mut list = tap.url.clone();
    let mut seen: Vec<String> = Vec::new();
    // Pieces last some seconds, so this is a few minutes at most.
    for _ in 0..40 {
        let (address, text) = net::playlist(&list)?;
        let text = String::from_utf8_lossy(&text);
        if text.contains("#EXT-X-MAP") {
            break;
        }
        let pieces = pieces(&text);
        let Some((first, seconds)) = pieces.first() else {
            break;
        };
        if *seconds == 0.0 {
            let next = net::joined(&address, first)?;
            if next == list {
                break;
            }
            list = next;
            continue;
        }
        for (piece, seconds) in pieces {
            let piece = net::joined(&address, piece)?;
            if seen.contains(&piece) {
                continue;
            }
            if PLAY_ID.load(SeqCst) != id {
                return Ok(());
            }
            let bytes = net::bytes(&piece, 2 << 20)?;
            if !tap.add(&bytes, seconds.clamp(0.1, 30.0)) {
                return Ok(());
            }
            seen.push(piece);
        }
        thread::sleep(Duration::from_secs(4));
        if PLAY_ID.load(SeqCst) != id {
            break;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const CASES: &str = include_str!("../../testdata/loudness.txt");

    fn cases(kind: &str) -> impl Iterator<Item = Vec<&str>> {
        let fields = CASES.lines().map(|l| l.split('\t').collect::<Vec<_>>());
        fields.filter(move |f| f[0] == kind).map(|f| f[1..].into())
    }

    #[test]
    fn the_meter_agrees_with_ffmpeg() {
        let mut count = 0;
        for case in cases("tone") {
            let (rate, channels): (u32, usize) =
                (case[0].parse().unwrap(), case[1].parse().unwrap());
            let hertz: f64 = case[2].parse().unwrap();
            let mut meter = Meter::new(rate, channels);
            let mut at = 0;
            for part in case[3].split(',') {
                let (loud, seconds) = part.split_once(' ').unwrap();
                let loud: f64 = loud.parse().unwrap();
                let until = at + rate * seconds.parse::<u32>().unwrap();
                meter.add((at..until).flat_map(|i| {
                    let wave = (i as f64 * 2.0 * PI * hertz / rate as f64).sin();
                    let sample = (wave * loud * 32767.0).round() as i16;
                    std::iter::repeat_n(sample, channels)
                }));
                at = until;
            }
            match case[4].parse::<f64>() {
                Ok(wanted) => assert!((meter.lufs().unwrap() - wanted).abs() <= 0.1, "{case:?}"),
                Err(_) => assert_eq!(meter.lufs(), None),
            }
            count += 1;
        }
        assert_eq!(count, 8);
    }

    #[test]
    fn only_loud_stations_are_turned_down() {
        for case in cases("gain") {
            let lufs = case[0].parse();
            let level = Level {
                seconds: if lufs.is_ok() { 45 } else { 0 },
                lufs: lufs.unwrap_or(0.0),
                trim: case[1].parse().unwrap(),
            };
            assert_eq!(level.gain(), case[2].parse::<f64>().unwrap(), "{case:?}");
        }
        assert!((factor(-6.0) - 0.501).abs() < 0.001);
    }

    #[test]
    fn levels_survive_a_round_trip_and_bad_lines() {
        let text = "-9.5\t45\t-3\thttp://a\n0.0\t0\t6\thttp://b\n";
        let levels = Levels::parse(&format!(
            "x\n{text}NaN\t45\t0\thttp://c\n-9\t45\thttp://d\n"
        ));
        assert_eq!(levels.text(), text);
        assert_eq!(levels.of("http://a").gain(), -11.5);
        assert_eq!(levels.of("http://none"), Level::default());
    }

    #[test]
    #[ignore = "needs the network"]
    fn stations_are_measured_as_they_arrive() {
        // Two in pieces, AAC and a transport stream, and one plain stream.
        let urls = [
            "https://dygedge.radyotvonline.net/radyoeksen/playlist.m3u8",
            "http://as-hls-ww-live.akamaized.net/pool_81827798/live/ww/bbc_6music/bbc_6music.isml/bbc_6music-audio%3d320000.norewind.m3u8",
            "https://ice1.somafm.com/groovesalad-128-mp3",
        ];
        let id = PLAY_ID.load(SeqCst);
        for url in urls {
            thread::spawn(move || crate::stream::run(id, url.into(), 0, Some(Tap::new(url, 0))));
        }
        let mut got = Vec::new();
        for _ in 0..60 {
            thread::sleep(Duration::from_secs(1));
            got.append(&mut lock(&MEASURED));
            if urls.iter().all(|url| got.iter().any(|(u, ..)| u == url)) {
                break;
            }
        }
        PLAY_ID.fetch_add(1, SeqCst);
        println!("{got:#?}");
        for url in urls {
            let (_, lufs, _) = got.iter().find(|(u, ..)| u == url).expect(url);
            assert!((-40.0..0.0).contains(lufs), "{url} {lufs}");
        }
    }

    #[test]
    fn playlists() {
        let master = "#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=1\nlow.m3u8\n";
        assert_eq!(pieces(master), [("low.m3u8", 0.0)]);
        let list = "#EXTM3U\r\n#EXT-X-TARGETDURATION:3\r\n#EXTINF:2.995,\r\na.aac\r\n#EXTINF:3, x\r\nb.aac\r\n";
        assert_eq!(pieces(list), [("a.aac", 2.995), ("b.aac", 3.0)]);
        assert_eq!(pieces("#EXTM3U\n#EXTINF:-1,Radio\nhttp://a\n"), []);
    }
}
