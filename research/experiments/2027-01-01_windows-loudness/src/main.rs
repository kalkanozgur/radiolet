// Experiment: decode MP3/AAC bytes held in memory with Media Foundation and measure BS.1770 loudness.
use std::f64::consts::PI;
use windows::core::Result;
use windows::Win32::{Foundation::FILETIME, Media::MediaFoundation::*, System::{Com::*, ProcessStatus::*, Threading::*}, UI::Shell::SHCreateMemStream};

struct Biquad { b: [f64; 3], a: [f64; 2], z: Vec<[f64; 2]> }
impl Biquad {
    fn run(&mut self, c: usize, x: f64) -> f64 {
        let z = &mut self.z[c];
        let y = self.b[0] * x + z[0];
        z[0] = self.b[1] * x - self.a[0] * y + z[1];
        z[1] = self.b[2] * x - self.a[1] * y;
        y
    }
}
struct Meter { shelf: Biquad, pass: Biquad, ch: usize, step: usize, n: usize, sum: f64, hundred: Vec<f64> }
impl Meter {
    fn new(rate: f64, ch: usize) -> Self {
        let (k, q) = ((PI * 1681.974450955533 / rate).tan(), 0.7071752369554196);
        let vh = 10f64.powf(3.999843853973347 / 20.0);
        let vb = vh.powf(0.4996667741545416);
        let a0 = 1.0 + k / q + k * k;
        let shelf = Biquad { b: [(vh + vb * k / q + k * k) / a0, 2.0 * (k * k - vh) / a0, (vh - vb * k / q + k * k) / a0],
            a: [2.0 * (k * k - 1.0) / a0, (1.0 - k / q + k * k) / a0], z: vec![[0.0; 2]; ch] };
        let (k, q) = ((PI * 38.13547087602444 / rate).tan(), 0.5003270373238773);
        let a0 = 1.0 + k / q + k * k;
        let pass = Biquad { b: [1.0, -2.0, 1.0], a: [2.0 * (k * k - 1.0) / a0, (1.0 - k / q + k * k) / a0], z: vec![[0.0; 2]; ch] };
        Meter { shelf, pass, ch, step: (rate / 10.0) as usize, n: 0, sum: 0.0, hundred: vec![] }
    }
    fn add(&mut self, pcm: &[i16]) {
        for f in pcm.chunks_exact(self.ch) {
            for (c, s) in f.iter().enumerate() {
                let x = self.shelf.run(c, *s as f64 / 32768.0);
                let y = self.pass.run(c, x);
                self.sum += y * y;
            }
            self.n += 1;
            if self.n == self.step { self.hundred.push(self.sum / self.n as f64); self.n = 0; self.sum = 0.0; }
        }
    }
    fn lufs(&self) -> f64 {
        let l = |p: f64| -0.691 + 10.0 * p.log10();
        let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
        let blocks: Vec<f64> = self.hundred.windows(4).map(mean).filter(|p| l(*p) > -70.0).collect();
        let gate = l(mean(&blocks)) - 10.0;
        l(mean(&blocks.into_iter().filter(|p| l(*p) > gate).collect::<Vec<_>>()))
    }
}
unsafe fn measure(bytes: &[u8]) -> Result<(f64, f64)> {
    let stream = SHCreateMemStream(Some(bytes)).unwrap();
    let source = MFCreateMFByteStreamOnStream(&stream)?;
    let reader = MFCreateSourceReaderFromByteStream(&source, None)?;
    let first = MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32;
    let want = MFCreateMediaType()?;
    want.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
    want.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_PCM)?;
    want.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16)?;
    reader.SetCurrentMediaType(first, None, &want)?;
    let got = reader.GetCurrentMediaType(first)?;
    let (rate, ch) = (got.GetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND)?, got.GetUINT32(&MF_MT_AUDIO_NUM_CHANNELS)?);
    let mut meter = Meter::new(rate as f64, ch as usize);
    loop {
        let (mut flags, mut sample) = (0u32, None);
        reader.ReadSample(first, 0, None, Some(&mut flags), None, Some(&mut sample))?;
        if let Some(s) = sample {
            let buffer = s.ConvertToContiguousBuffer()?;
            let (mut p, mut len) = (std::ptr::null_mut(), 0);
            buffer.Lock(&mut p, None, Some(&mut len))?;
            meter.add(std::slice::from_raw_parts(p as *const i16, len as usize / 2));
            buffer.Unlock()?;
        }
        if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 { break; }
    }
    Ok((meter.lufs(), meter.hundred.len() as f64 / 10.0))
}
unsafe fn cpu() -> f64 {
    let mut t = [FILETIME::default(); 4];
    let [a, b, c, d] = &mut t;
    let _ = GetProcessTimes(GetCurrentProcess(), a, b, c, d);
    let s = |f: FILETIME| ((f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64) as f64 / 1e7;
    s(t[2]) + s(t[3])
}
unsafe fn private() -> f64 {
    let mut m = PROCESS_MEMORY_COUNTERS_EX::default();
    let _ = GetProcessMemoryInfo(GetCurrentProcess(), &mut m as *mut _ as *mut _, size_of_val(&m) as u32);
    m.PrivateUsage as f64 / 1048576.0
}
fn main() -> Result<()> {
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
        let before = private();
        MFStartup(MF_VERSION, MFSTARTUP_LITE)?;
        println!("bos {before:.1} MB, MF acik {:.1} MB", private());
        for f in std::env::args().skip(1) {
            let bytes = std::fs::read(&f).unwrap();
            let c = cpu();
            match measure(&bytes) {
                Ok((l, secs)) => println!("{f}\t{l:.1}\t{secs:.0}\t{:.0} ms\t{:.1} MB", (cpu() - c) * 1000.0, private()),
                Err(e) => println!("{f}\tHATA {e}"),
            }
        }
        MFShutdown()?;
    }
    Ok(())
}
