//! Real microphone capture on Windows through the WinMM waveIn API.
//!
//! Records mono 16 kHz 16-bit PCM into a temporary WAV while the capture
//! thread polls six small buffers. Each finished buffer updates the shared
//! input level (0–1000, computed from the real PCM RMS) so the keyboard can
//! draw a live waveform, and is appended to the WAV file. Stopping sets a
//! flag, drains the device and finalizes the RIFF header.

use std::fs::{File, OpenOptions};
use std::io::{Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU16, Ordering};
use std::sync::mpsc;
use std::thread::JoinHandle;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use windows_sys::Win32::Media::Audio::{
    CALLBACK_NULL, HWAVEIN, WAVE_FORMAT_PCM, WAVE_MAPPER, WAVEFORMATEX, WAVEHDR, waveInAddBuffer,
    waveInClose, waveInOpen, waveInPrepareHeader, waveInReset, waveInStart, waveInStop,
    waveInUnprepareHeader,
};

const SAMPLE_RATE: u32 = 16_000;
const BUFFERS: usize = 6;
const BUFFER_BYTES: usize = 3_200; // 100 ms of mono 16-bit audio
const WHDR_DONE: u32 = 0x0000_0001;
const WAVE_HEADER_BYTES: u32 = 44;
/// Lowest sample magnitude treated as audible audio (~-66 dBFS). Digital
/// silence stays at a few least-significant bits and must not be sent to
/// whisper.cpp, which can hallucinate text from a silent recording.
const AUDIBLE_PEAK_MIN: i16 = 16;

/// Flags for a returned capture buffer: clear only `WHDR_DONE` and keep
/// `WHDR_PREPARED`, otherwise `waveInAddBuffer` rejects the buffer and the
/// recording stops after the first queued buffers.
fn flags_for_requeue(flags: u32) -> u32 {
    flags & !WHDR_DONE
}

/// True when 16-bit PCM bytes contain at least one audible sample.
fn has_audible_audio(pcm: &[u8]) -> bool {
    pcm.as_chunks::<2>().0.iter().any(|pair| {
        let sample = i16::from_le_bytes(*pair);
        sample.unsigned_abs() >= AUDIBLE_PEAK_MIN as u16
    })
}

static INPUT_LEVEL: AtomicU16 = AtomicU16::new(0);

/// Current microphone level (0–1000) from the real captured PCM samples.
pub fn current_level() -> u16 {
    INPUT_LEVEL.load(Ordering::Relaxed)
}

/// Session recorder used for push-to-talk capture. Windows uses the system
/// audio device directly; the variant exists for API compatibility with the
/// Linux recorder selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Recorder {
    PwRecord,
    Parecord,
    Arecord,
}

impl Recorder {
    pub fn binary(self) -> &'static str {
        "winmm"
    }

    pub fn args(self, path: &Path) -> Vec<String> {
        vec![path.to_string_lossy().into_owned()]
    }

    pub fn all() -> [Recorder; 3] {
        [Self::PwRecord, Self::Parecord, Self::Arecord]
    }
}

pub fn find_recorder() -> Option<Recorder> {
    Some(Recorder::PwRecord)
}

/// An in-progress Windows microphone recording.
pub struct Recording {
    stop: Arc<AtomicBool>,
    failed: Arc<AtomicBool>,
    join: Option<JoinHandle<()>>,
    path: PathBuf,
}

impl Recording {
    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn tool(&self) -> Recorder {
        Recorder::PwRecord
    }

    /// Stop capturing, finalize the WAV header and return the file when the
    /// capture succeeded and it contains at least a short audible chunk.
    pub fn finish(mut self) -> Result<PathBuf, String> {
        self.stop_and_join();
        if self.failed.load(Ordering::SeqCst) {
            let _ = std::fs::remove_file(&self.path);
            return Err("microphone capture failed".into());
        }
        let data = std::fs::read(&self.path).unwrap_or_default();
        let pcm = data.get(WAVE_HEADER_BYTES as usize..).unwrap_or(&[]);
        if pcm.len() <= 320 || !has_audible_audio(pcm) {
            let _ = std::fs::remove_file(&self.path);
            return Err("no audio was recorded".into());
        }
        Ok(self.path.clone())
    }

    fn stop_and_join(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(handle) = self.join.take() {
            let _ = handle.join();
        }
        INPUT_LEVEL.store(0, Ordering::Relaxed);
    }
}

impl Drop for Recording {
    fn drop(&mut self) {
        let stopping = self.join.is_some();
        self.stop_and_join();
        if stopping && self.path.is_file() {
            // Dropping without `finish` (cancel or private mode) removes the
            // temporary recording, never leaving captured audio behind.
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

fn temp_wav_path() -> PathBuf {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|value| value.as_millis())
        .unwrap_or(0);
    std::env::temp_dir().join(format!("kibo-voice-{}-{stamp}.wav", std::process::id()))
}

fn write_header(file: &mut File, data_len: u32) -> std::io::Result<()> {
    let riff_len = data_len.saturating_add(36);
    file.seek(SeekFrom::Start(0))?;
    file.write_all(b"RIFF")?;
    file.write_all(&riff_len.to_le_bytes())?;
    file.write_all(b"WAVEfmt ")?;
    file.write_all(&16u32.to_le_bytes())?;
    file.write_all(&1u16.to_le_bytes())?;
    file.write_all(&1u16.to_le_bytes())?;
    file.write_all(&SAMPLE_RATE.to_le_bytes())?;
    file.write_all(&(SAMPLE_RATE * 2).to_le_bytes())?;
    file.write_all(&2u16.to_le_bytes())?;
    file.write_all(&16u16.to_le_bytes())?;
    file.write_all(b"data")?;
    file.write_all(&data_len.to_le_bytes())?;
    Ok(())
}

fn capture(
    path: PathBuf,
    stop: Arc<AtomicBool>,
    failed: Arc<AtomicBool>,
    ready: mpsc::Sender<Result<(), String>>,
) {
    let format = WAVEFORMATEX {
        wFormatTag: WAVE_FORMAT_PCM as u16,
        nChannels: 1,
        nSamplesPerSec: SAMPLE_RATE,
        nAvgBytesPerSec: SAMPLE_RATE * 2,
        nBlockAlign: 2,
        wBitsPerSample: 16,
        cbSize: 0,
    };
    let mut handle: HWAVEIN = std::ptr::null_mut();
    // SAFETY: `handle` and `format` are valid for the call; CALLBACK_NULL
    // selects polling mode with no callback pointer.
    let open = unsafe { waveInOpen(&mut handle, WAVE_MAPPER, &format, 0, 0, CALLBACK_NULL) };
    if open != 0 {
        let _ = ready.send(Err(format!(
            "microphone unavailable (waveInOpen error {open})"
        )));
        return;
    }
    let mut file = match OpenOptions::new()
        .create(true)
        .truncate(true)
        .read(true)
        .write(true)
        .open(&path)
    {
        Ok(file) => file,
        Err(err) => {
            // SAFETY: handle was opened successfully.
            unsafe { waveInClose(handle) };
            let _ = ready.send(Err(format!("voice file: {err}")));
            return;
        }
    };
    let mut samples: Vec<Vec<i16>> = vec![vec![0i16; BUFFER_BYTES / 2]; BUFFERS];
    let mut headers: Vec<WAVEHDR> = (0..BUFFERS)
        .map(|_| WAVEHDR {
            lpData: std::ptr::null_mut(),
            dwBufferLength: BUFFER_BYTES as u32,
            dwBytesRecorded: 0,
            dwUser: 0,
            dwFlags: 0,
            dwLoops: 0,
            lpNext: std::ptr::null_mut(),
            reserved: 0,
        })
        .collect();
    let mut prepared = 0usize;
    for index in 0..BUFFERS {
        headers[index].lpData = samples[index].as_mut_ptr().cast();
        // SAFETY: header points at valid buffer memory and the handle is open.
        let status = unsafe {
            waveInPrepareHeader(
                handle,
                &mut headers[index],
                std::mem::size_of::<WAVEHDR>() as u32,
            )
        };
        if status != 0 {
            break;
        }
        prepared += 1;
        // SAFETY: prepared header belongs to this handle.
        if unsafe {
            waveInAddBuffer(
                handle,
                &mut headers[index],
                std::mem::size_of::<WAVEHDR>() as u32,
            )
        } != 0
        {
            break;
        }
    }
    if prepared < BUFFERS {
        cleanup(handle, &mut headers[..prepared]);
        let _ = ready.send(Err("microphone buffers unavailable".into()));
        return;
    }
    if let Err(err) = write_header(&mut file, 0) {
        cleanup(handle, &mut headers);
        let _ = ready.send(Err(format!("voice file: {err}")));
        return;
    }
    // SAFETY: all buffers are queued on the open handle.
    let started = unsafe { waveInStart(handle) };
    if started != 0 {
        cleanup(handle, &mut headers);
        let _ = ready.send(Err(format!("microphone start error {started}")));
        return;
    }
    let _ = ready.send(Ok(()));

    let mut data_len: u32 = 0;
    while !stop.load(Ordering::SeqCst) {
        let mut progressed = false;
        let mut requeue_failed = false;
        for index in 0..BUFFERS {
            let done = headers[index].dwFlags & WHDR_DONE != 0;
            if !done {
                continue;
            }
            progressed = true;
            let recorded = (headers[index].dwBytesRecorded as usize).min(BUFFER_BYTES);
            let count = recorded / 2;
            let chunk = &samples[index][..count];
            if !chunk.is_empty() {
                let sum: f64 = chunk
                    .iter()
                    .map(|sample| {
                        let value = f64::from(*sample);
                        value * value
                    })
                    .sum();
                let rms = (sum / chunk.len() as f64).sqrt();
                let level = ((rms / 32_768.0) * 6_000.0).clamp(0.0, 1_000.0) as u16;
                INPUT_LEVEL.store(level, Ordering::Relaxed);
                let bytes: &[u8] =
                    unsafe { std::slice::from_raw_parts(chunk.as_ptr().cast::<u8>(), count * 2) };
                if file.write_all(bytes).is_ok() {
                    data_len = data_len.saturating_add(bytes.len() as u32);
                }
            }
            headers[index].dwBytesRecorded = 0;
            headers[index].dwFlags = flags_for_requeue(headers[index].dwFlags);
            // SAFETY: header was returned by the driver and is re-queued.
            if unsafe {
                waveInAddBuffer(
                    handle,
                    &mut headers[index],
                    std::mem::size_of::<WAVEHDR>() as u32,
                )
            } != 0
            {
                failed.store(true, Ordering::SeqCst);
                requeue_failed = true;
                break;
            }
        }
        if requeue_failed {
            break;
        }
        if !progressed {
            std::thread::sleep(Duration::from_millis(10));
        }
    }
    // SAFETY: stop and drain the device before unpreparing buffers.
    unsafe {
        waveInStop(handle);
        waveInReset(handle);
    }
    for header in headers.iter_mut() {
        // SAFETY: header was prepared on this handle.
        unsafe {
            waveInUnprepareHeader(handle, header, std::mem::size_of::<WAVEHDR>() as u32);
        }
    }
    // SAFETY: all buffers are returned and the handle is open.
    unsafe { waveInClose(handle) };
    let _ = file.seek(SeekFrom::End(0));
    let _ = write_header(&mut file, data_len);
    let _ = file.flush();
}

fn cleanup(handle: HWAVEIN, headers: &mut [WAVEHDR]) {
    // SAFETY: stop/reset/unprepare/close an open handle with prepared headers.
    unsafe {
        waveInStop(handle);
        waveInReset(handle);
        for header in headers.iter_mut() {
            waveInUnprepareHeader(handle, header, std::mem::size_of::<WAVEHDR>() as u32);
        }
        waveInClose(handle);
    }
}

/// Start recording from the default microphone.
pub fn start() -> Result<Recording, String> {
    let path = temp_wav_path();
    let stop = Arc::new(AtomicBool::new(false));
    let failed = Arc::new(AtomicBool::new(false));
    let (tx, rx) = mpsc::channel();
    let thread_path = path.clone();
    let thread_stop = Arc::clone(&stop);
    let thread_failed = Arc::clone(&failed);
    let join = std::thread::spawn(move || capture(thread_path, thread_stop, thread_failed, tx));
    match rx.recv_timeout(Duration::from_secs(3)) {
        Ok(Ok(())) => Ok(Recording {
            stop,
            failed,
            join: Some(join),
            path,
        }),
        Ok(Err(message)) => {
            let _ = join.join();
            Err(message)
        }
        Err(_) => {
            stop.store(true, Ordering::SeqCst);
            let _ = join.join();
            Err("microphone did not start".into())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WHDR_PREPARED: u32 = 0x0000_0002;

    #[test]
    fn requeue_clears_done_and_keeps_prepared() {
        assert_eq!(flags_for_requeue(WHDR_PREPARED | WHDR_DONE), WHDR_PREPARED);
        assert_eq!(flags_for_requeue(WHDR_PREPARED), WHDR_PREPARED);
        assert_eq!(flags_for_requeue(WHDR_DONE), 0);
    }

    #[test]
    fn audible_audio_rejects_silence_and_accepts_speech_level_samples() {
        assert!(!has_audible_audio(&[]));
        assert!(!has_audible_audio(&[0, 0, 0, 0]));
        assert!(!has_audible_audio(&1i16.to_le_bytes()));
        assert!(!has_audible_audio(&(AUDIBLE_PEAK_MIN - 1).to_le_bytes()));
        assert!(has_audible_audio(&AUDIBLE_PEAK_MIN.to_le_bytes()));
        assert!(has_audible_audio(&(-AUDIBLE_PEAK_MIN).to_le_bytes()));
    }
}
