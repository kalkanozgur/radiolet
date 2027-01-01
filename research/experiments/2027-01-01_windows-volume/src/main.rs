// Experiment: which amplitude does MediaPlayer.Volume stand for? Plays a tone too quiet to hear
// (-50 dBFS) and reads the peak meter of this process' own audio session.
use std::{f64::consts::PI, thread::sleep, time::Duration};
use windows::{
    Foundation::Uri, Media::{Core::MediaSource, Playback::MediaPlayer},
    Win32::{Media::Audio::{Endpoints::*, *}, System::Com::*},
    core::*,
};
fn main() -> Result<()> {
    let path = std::env::args().nth(1).expect("wav path, with /");
    let data: Vec<u8> = (0..48000 * 30).flat_map(|i| {
        let v = ((i as f64 * 2.0 * PI * 1000.0 / 48000.0).sin() * 32768.0 * 10f64.powf(-50.0 / 20.0)) as i16;
        [v.to_le_bytes(), v.to_le_bytes()].concat()
    }).collect();
    let mut wav = b"RIFF".to_vec();
    wav.extend((36 + data.len() as u32).to_le_bytes());
    wav.extend(b"WAVEfmt \x10\0\0\0\x01\0\x02\0");
    wav.extend(48000u32.to_le_bytes());
    wav.extend(192000u32.to_le_bytes());
    wav.extend(b"\x04\0\x10\0data");
    wav.extend((data.len() as u32).to_le_bytes());
    wav.extend(data);
    std::fs::write(&path, wav).unwrap();
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
        let player = MediaPlayer::new()?;
        player.SetSource(&MediaSource::CreateFromUri(&Uri::CreateUri(&HSTRING::from(format!("file:///{path}")))?)?)?;
        player.Play()?;
        sleep(Duration::from_millis(1500));
        let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let device = all.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
        let manager: IAudioSessionManager2 = device.Activate(CLSCTX_ALL, None)?;
        // The session's meter does not see the player's volume; the device's does.
        let out: IAudioMeterInformation = device.Activate(CLSCTX_ALL, None)?;
        let sessions = manager.GetSessionEnumerator()?;
        for i in 0..sessions.GetCount()? {
            let session: IAudioSessionControl2 = sessions.GetSession(i)?.cast()?;
            if session.GetProcessId()? != std::process::id() { continue; }
            let (meter, simple): (IAudioMeterInformation, ISimpleAudioVolume) = (session.cast()?, session.cast()?);
            for v in [1.0, 0.5, 0.5, 0.1, 0.1, 0.25, 0.3, 0.3001, 1.0, 1.0] {
                player.SetVolume(v)?;
                sleep(Duration::from_millis(1200));
                let peak = |m: &IAudioMeterInformation| 20.0 * (0..20).map(|_| { sleep(Duration::from_millis(15)); m.GetPeakValue().unwrap_or(0.0) }).fold(0.0, f32::max).log10();
                let (peak, device) = (peak(&meter), peak(&out));
                println!("volume {v}\tsession peak {peak:.1} dBFS\tdevice peak {device:.1}\tlinear would be {:.1}\tsession volume {}", -50.0 + 20.0 * v.log10(), simple.GetMasterVolume()?);
            }
        }
    }
    Ok(())
}
