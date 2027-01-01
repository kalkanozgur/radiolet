//! Plays a station over one connection of our own: takes the song titles out, keeps some audio
//! ready and reconnects while that audio plays. Left alone, Windows' player starts with too
//! little in reserve and stops several times in the first half minute.
use crate::{
    PLAY_ID, SONG, WM_SONG, WM_SOURCE, lock,
    loudness::{self, Tap},
    net, post,
};
use std::{
    collections::VecDeque,
    mem::take,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU32, Ordering::SeqCst},
    },
    thread,
    time::{Duration, Instant},
};
use windows::{
    Foundation::{TimeSpan, TypedEventHandler, Uri},
    Media::{
        Core::{
            AudioStreamDescriptor, MediaSource, MediaStreamSample, MediaStreamSource,
            MediaStreamSourceSampleRequest, MediaStreamSourceSampleRequestDeferral,
        },
        MediaProperties::AudioEncodingProperties,
    },
    Storage::Streams::{Buffer, DataReader, DataWriter, InputStreamOptions},
    Web::Http::{HttpCompletionOption, HttpMethod, HttpRequestMessage, HttpResponseMessage},
    Win32::Foundation::E_FAIL,
    core::{Error, Result, h},
};

/// Audio to have ready before sound starts, and again after it ran dry.
pub static BUFFER_MS: AtomicU32 = AtomicU32::new(3000);
/// What the UI thread should play for a play id; no source means "let Windows open the address".
pub static SOURCE: Mutex<Option<(u32, Option<MediaSource>)>> = Mutex::new(None);
/// The open connection, so that stopping can cut a read that is still waiting.
static OPEN: Mutex<Option<(u32, HttpResponseMessage)>> = Mutex::new(None);

const SECOND: i64 = 10_000_000; // in 100 ns units, as Windows counts media time
const CHUNK: i64 = SECOND / 5;
/// A server that sends faster than real time is held back here.
const MOST: i64 = 40 * SECOND;

fn stale(id: u32) -> bool {
    PLAY_ID.load(SeqCst) != id
}

/// Closes the connection of a play id that is over; a newer one stays.
pub fn close() {
    let open = lock(&OPEN).take_if(|(id, _)| stale(*id));
    if let Some((_, response)) = open {
        let _ = response.Close();
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Frame {
    aac: bool,
    rate: u32,
    channels: u32,
    kbps: u32,
    samples: u32,
    len: usize,
}

/// Reads the MP3 or AAC (ADTS) frame header at the start of `b`.
fn frame(b: &[u8]) -> Option<Frame> {
    const RATES: [u32; 13] = [
        96000, 88200, 64000, 48000, 44100, 32000, 24000, 22050, 16000, 12000, 11025, 8000, 7350,
    ];
    const KBPS_1: [u32; 14] = [
        32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320,
    ];
    const KBPS_2: [u32; 14] = [8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160];
    let b: &[u8; 7] = b.first_chunk()?;
    if b[0] != 0xFF || b[1] & 0xE0 != 0xE0 {
        return None;
    }
    if b[1] & 0xF6 == 0xF0 {
        let len = (b[3] as usize & 3) << 11 | (b[4] as usize) << 3 | b[5] as usize >> 5;
        return (len > 7).then_some(Frame {
            aac: true,
            rate: *RATES.get(b[2] as usize >> 2 & 15)?,
            channels: ((b[2] as u32 & 1) << 2 | b[3] as u32 >> 6).max(1),
            kbps: 128,
            samples: 1024 * (b[6] as u32 % 4 + 1),
            len,
        });
    }
    let version = b[1] >> 3 & 3; // 3: MPEG 1, 2: MPEG 2, 0: MPEG 2.5
    if version == 1 || b[1] >> 1 & 3 != 1 {
        return None;
    }
    let (table, samples, shift) = match version {
        3 => (KBPS_1, 1152, 0),
        2 => (KBPS_2, 576, 1),
        _ => (KBPS_2, 576, 2),
    };
    let kbps = *table.get((b[2] as usize >> 4).checked_sub(1)?)?;
    let rate = [44100, 48000, 32000].get(b[2] as usize >> 2 & 3)? >> shift;
    Some(Frame {
        aac: false,
        rate,
        channels: if b[3] >> 6 == 3 { 1 } else { 2 },
        kbps,
        samples,
        len: (samples / 8 * kbps * 1000 / rate) as usize + (b[2] as usize >> 1 & 1),
    })
}

/// Takes the next whole frame off `buf` from `at` on, skipping anything that is not audio.
/// A frame counts only when another one of the same kind follows it.
fn next_frame(buf: &[u8], at: &mut usize) -> Option<(Frame, usize)> {
    while buf.len() - *at >= 7 {
        if let Some(f) = frame(&buf[*at..]) {
            let after = *at + f.len;
            if buf.len() < after + 7 {
                return None;
            }
            if frame(&buf[after..]).is_some_and(|n| (n.aac, n.rate) == (f.aac, f.rate)) {
                let start = *at;
                *at = after;
                return Some((f, start));
            }
        }
        *at += 1;
    }
    None
}

/// Separates the titles a server mixes into the audio every `interval` bytes; 0 means none.
struct Titles {
    interval: usize,
    audio_left: usize,
    title_left: usize,
    text: Vec<u8>,
}

impl Titles {
    fn new(interval: usize) -> Self {
        Self {
            interval,
            audio_left: interval,
            title_left: 0,
            text: Vec::new(),
        }
    }

    fn split(&mut self, mut bytes: &[u8], audio: &mut Vec<u8>) -> Option<String> {
        if self.interval == 0 {
            audio.extend(bytes);
            return None;
        }
        let mut title = None;
        while let Some(&first) = bytes.first() {
            if self.title_left > 0 {
                let (part, rest) = bytes.split_at(self.title_left.min(bytes.len()));
                self.text.extend(part);
                self.title_left -= part.len();
                bytes = rest;
                if self.title_left == 0 {
                    title = Some(net::parse_title(&net::decode(&take(&mut self.text))));
                    self.audio_left = self.interval;
                }
            } else if self.audio_left > 0 {
                let (part, rest) = bytes.split_at(self.audio_left.min(bytes.len()));
                audio.extend(part);
                self.audio_left -= part.len();
                bytes = rest;
            } else {
                self.title_left = first as usize * 16;
                if first == 0 {
                    self.audio_left = self.interval;
                }
                bytes = &bytes[1..];
            }
        }
        title
    }
}

#[derive(Default)]
struct Chunk {
    data: Vec<u8>,
    start: i64,
    length: i64,
    title: Option<String>,
}

type Request = (
    MediaStreamSourceSampleRequest,
    MediaStreamSourceSampleRequestDeferral,
);

#[derive(Default)]
struct Queue {
    chunks: VecDeque<Chunk>,
    waiting: Option<Request>,
    flowing: bool,
    ended: bool,
}

impl Queue {
    fn length(&self) -> i64 {
        self.chunks.iter().map(|c| c.length).sum()
    }

    /// The next answer for the player: a chunk, or none at the end of the stream.
    fn next(&mut self) -> Option<(Request, Option<Chunk>)> {
        let enough = BUFFER_MS.load(SeqCst) as i64 * SECOND / 1000;
        self.flowing = !self.chunks.is_empty() && (self.flowing || self.length() >= enough);
        if !self.flowing && !self.ended {
            return None;
        }
        let request = self.waiting.take()?;
        Some((request, self.chunks.pop_front()))
    }
}

struct Player {
    id: u32,
    hwnd: isize,
    queue: Mutex<Queue>,
}

impl Player {
    /// Answers the player if there is enough audio. The lock is not held while calling Windows,
    /// which may ask for the next chunk at once.
    fn supply(&self) -> Result<()> {
        let Some(((request, deferral), chunk)) = lock(&self.queue).next() else {
            return Ok(());
        };
        if let Some(chunk) = chunk {
            let writer = DataWriter::new()?;
            writer.WriteBytes(&chunk.data)?;
            let time = |t| TimeSpan { duration: t };
            let sample =
                MediaStreamSample::CreateFromBuffer(&writer.DetachBuffer()?, time(chunk.start))?;
            sample.SetDuration(time(chunk.length))?;
            request.SetSample(&sample)?;
            if let Some(title) = chunk.title {
                self.announce(title);
            }
        }
        deferral.Complete()
    }

    fn announce(&self, title: String) {
        let mut song = lock(&SONG);
        if !stale(self.id) && *song != title {
            *song = title;
            post(self.hwnd, WM_SONG, self.id);
        }
    }

    fn source(self: &Arc<Self>, f: &Frame) -> Result<MediaSource> {
        let (rate, channels, bits) = (f.rate, f.channels, f.kbps * 1000);
        let format = if f.aac {
            AudioEncodingProperties::CreateAacAdts(rate, channels, bits)?
        } else {
            AudioEncodingProperties::CreateMp3(rate, channels, bits)?
        };
        let stream =
            MediaStreamSource::CreateFromDescriptor(&AudioStreamDescriptor::Create(&format)?)?;
        stream.SetBufferTime(TimeSpan {
            duration: SECOND / 2,
        })?;
        let player = self.clone();
        stream.SampleRequested(&TypedEventHandler::new(
            move |_,
                  args: windows::core::Ref<
                windows::Media::Core::MediaStreamSourceSampleRequestedEventArgs,
            >| {
                let request = args.ok()?.Request()?;
                let deferral = request.GetDeferral()?;
                lock(&player.queue).waiting = Some((request, deferral));
                player.supply()
            },
        ))?;
        MediaSource::CreateFromMediaStreamSource(&stream)
    }
}

fn offer(hwnd: isize, id: u32, source: Option<MediaSource>) {
    *lock(&SOURCE) = Some((id, source));
    post(hwnd, WM_SOURCE, id);
}

struct Reader {
    url: String,
    player: Arc<Player>,
    /// Kind of audio offered to the player; every reconnect has to match it.
    format: Option<(bool, u32)>,
    samples: u64,
    heard: Instant,
    /// Listens along while the station's loudness is not known for good.
    tap: Option<Tap>,
}

impl Reader {
    /// Reads one connection until it ends.
    fn read(&mut self) -> Result<()> {
        let id = self.player.id;
        let uri = Uri::CreateUri(&self.url.as_str().into())?;
        let request = HttpRequestMessage::Create(&HttpMethod::Get()?, &uri)?;
        let headers = request.Headers()?;
        headers.TryAppendWithoutValidation(h!("Icy-MetaData"), h!("1"))?;
        let response = net::client()?
            .SendRequestWithOptionAsync(&request, HttpCompletionOption::ResponseHeadersRead)?
            .join()?;
        {
            let mut open = lock(&OPEN);
            if stale(id) {
                return response.Close();
            }
            *open = Some((id, response.clone()));
        }
        response.EnsureSuccessStatusCode()?;
        let kind = response.Content()?.Headers()?.ContentType()?.MediaType()?;
        let kind = kind.to_string_lossy().to_lowercase();
        let known = ["mpeg", "mp3", "aac", "aacp", "x-aac"];
        if !kind
            .strip_prefix("audio/")
            .is_some_and(|k| known.contains(&k))
        {
            return Err(Error::from_hresult(E_FAIL));
        }
        let interval = net::title_interval(&response)? as usize;
        if interval == 0 {
            crate::post(self.player.hwnd, crate::WM_NO_SONG, id);
        }
        let mut titles = Titles::new(interval);
        let input = response.Content()?.ReadAsInputStreamAsync()?.join()?;
        let buffer = Buffer::Create(16384)?;
        let (mut audio, mut chunk) = (Vec::new(), Chunk::default());
        let mut skipped = 0;
        loop {
            let got = input
                .ReadAsync(&buffer, 16384, InputStreamOptions::Partial)?
                .join()?;
            if got.Length()? == 0 || stale(id) {
                return Ok(());
            }
            let mut bytes = vec![0; got.Length()? as usize];
            DataReader::FromBuffer(&got)?.ReadBytes(&mut bytes)?;
            if let Some(title) = titles.split(&bytes, &mut audio) {
                // The first one is shown at once; later ones wait for their place in the sound.
                if lock(&SONG).is_empty() {
                    self.player.announce(title.clone());
                }
                chunk.title = Some(title);
            }
            let mut at = 0;
            while let Some((f, start)) = next_frame(&audio, &mut at) {
                let format = (f.aac, f.rate);
                if self.format.is_none() {
                    offer(self.player.hwnd, id, Some(self.player.source(&f)?));
                    self.format = Some(format);
                } else if self.format != Some(format) {
                    return Err(Error::from_hresult(E_FAIL));
                }
                let time = |samples: u64| (samples * SECOND as u64 / f.rate as u64) as i64;
                if chunk.data.is_empty() {
                    chunk.start = time(self.samples);
                }
                chunk.data.extend(&audio[start..at]);
                self.samples += f.samples as u64;
                chunk.length = time(self.samples) - chunk.start;
                if chunk.length >= CHUNK {
                    self.heard = Instant::now();
                    let seconds = chunk.length as f64 / SECOND as f64;
                    self.tap.take_if(|tap| !tap.add(&chunk.data, seconds));
                    lock(&self.player.queue).chunks.push_back(take(&mut chunk));
                    self.player.supply()?;
                }
            }
            audio.drain(..at);
            skipped += bytes.len();
            if self.format.is_none() && skipped > 1 << 17 {
                return Err(Error::from_hresult(E_FAIL)); // not audio we can cut up
            }
            while lock(&self.player.queue).length() > MOST && !stale(id) {
                thread::sleep(Duration::from_millis(200));
            }
        }
    }
}

/// Runs on its own thread until the station is stopped or changed.
pub fn run(id: u32, url: String, hwnd: isize, tap: Option<Tap>) {
    let player = Arc::new(Player {
        id,
        hwnd,
        queue: Mutex::default(),
    });
    let mut reader = Reader {
        url,
        player: player.clone(),
        format: None,
        samples: 0,
        heard: Instant::now(),
        tap,
    };
    while !stale(id) {
        let _ = reader.read();
        if reader.format.is_none() {
            // HLS, playlists and other formats: Windows knows more of them than we do.
            if !stale(id) {
                offer(hwnd, id, None);
                if let Some(tap) = reader.tap.take() {
                    // Without it the station just stays as loud as it is.
                    let _ = loudness::listen_to_pieces(id, tap);
                }
            }
            break;
        }
        // The audio in reserve keeps playing meanwhile.
        if reader.heard.elapsed() > Duration::from_secs(30) {
            break;
        }
        thread::sleep(Duration::from_millis(700));
    }
    lock(&player.queue).ended = true;
    let _ = player.supply();
    // An unanswered request would keep the player and this queue alive through each other.
    lock(&player.queue).waiting = None;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames() {
        // MPEG 1 layer III, 128 kbps, 44.1 kHz, stereo.
        let mp3 = frame(&[0xFF, 0xFB, 0x90, 0x00, 0, 0, 0]).unwrap();
        assert_eq!((mp3.len, mp3.rate, mp3.samples), (417, 44100, 1152));
        // ADTS, 44.1 kHz, stereo, 371 bytes.
        let aac = frame(&[0xFF, 0xF1, 0x50, 0x80, 0x2E, 0x7F, 0xFC]).unwrap();
        assert_eq!((aac.len, aac.rate, aac.channels), (371, 44100, 2));
        assert_eq!(frame(b"ID3\x04\0\0\0"), None);
        assert_eq!(frame(&[0xFF, 0xFB, 0xF0, 0, 0, 0, 0]), None);

        let mut one = vec![0u8; 417];
        one[..4].copy_from_slice(&[0xFF, 0xFB, 0x90, 0]);
        // Junk that looks like a header, two whole frames, and the start of a third.
        let data = [&[0xFF, 0xFB, 0x90, 1, 2][..], &one, &one, &one[..50]].concat();
        let mut at = 0;
        assert_eq!(next_frame(&data, &mut at).unwrap().1, 5);
        assert_eq!(next_frame(&data, &mut at).unwrap().1, 422);
        assert_eq!(next_frame(&data, &mut at), None);
        assert_eq!(at, 839);
    }

    #[test]
    fn titles_are_cut_out_wherever_reads_split() {
        let mut data = b"abcd".to_vec();
        data.push(2);
        data.extend(b"StreamTitle='X - Y';\0\0\0\0\0\0\0\0\0\0\0\0");
        data.extend(b"efgh\0ijkl");
        for size in 1..data.len() {
            let (mut titles, mut audio) = (Titles::new(4), Vec::new());
            let found: Vec<_> = data
                .chunks(size)
                .filter_map(|c| titles.split(c, &mut audio))
                .collect();
            assert_eq!(
                (audio.as_slice(), found),
                (&b"abcdefghijkl"[..], vec!["X - Y".into()])
            );
        }
    }
}
