//! System-Audio („was der PC abspielt“) aufnehmen: unter Windows per
//! WASAPI-Loopback, unter macOS über einen Core-Audio-Process-Tap (cpal, ab
//! macOS 14.6). Liefert 16 kHz mono an den Callback.

use super::resample::Resampler;
use super::SAMPLE_RATE;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;

pub struct Loopback {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Loopback {
    pub fn start(on_samples: impl FnMut(&[f32]) + Send + 'static) -> anyhow::Result<Self> {
        Self::start_with(std::time::Duration::from_secs(5), move |stop, ready| {
            #[cfg(any(windows, target_os = "macos"))]
            {
                let gate = stop.clone();
                let mut on_samples = on_samples;
                imp::run(&stop, move |data| {
                    if !gate.load(Ordering::Acquire) { on_samples(data); }
                }, ready)
            }
            #[cfg(not(any(windows, target_os = "macos")))]
            {
                let _ = (stop, ready, on_samples);
                anyhow::bail!("auf diesem System nicht verfügbar")
            }
        })
    }

    fn start_with(
        timeout: std::time::Duration,
        run: impl FnOnce(Arc<AtomicBool>, &std::sync::mpsc::Sender<Result<(), String>>) -> anyhow::Result<()> + Send + 'static,
    ) -> anyhow::Result<Self> {
        let (tx, rx) = std::sync::mpsc::channel();
        // Auch vor der Bereitschaftsmeldung muss jeder Fehlerpfad den Worker stoppen.
        let mut guard = Self { stop: Arc::new(AtomicBool::new(false)), thread: None };
        let stop = guard.stop.clone();
        guard.thread = Some(std::thread::Builder::new().name("loopback".into()).spawn(move || {
            if let Err(e) = run(stop, &tx) {
                log::error!("Loopback-Aufnahme beendet: {e:#}");
                let _ = tx.send(Err(format!("{e:#}")));
            }
        })?);
        match rx.recv_timeout(timeout) {
            Ok(Ok(())) => Ok(guard),
            Ok(Err(e)) => anyhow::bail!("System-Audio nicht verfügbar: {e}"),
            Err(_) => anyhow::bail!("System-Audio antwortet nicht"),
        }
    }

    pub fn stop(mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

impl Drop for Loopback {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        // Eine blockierende Gerätefreigabe darf das Start-Timeout nicht aushebeln.
        if let Some(worker) = self.thread.take() {
            let _ = std::thread::Builder::new().name("loopback-close".into()).spawn(move || { let _ = worker.join(); });
        }
    }
}

#[cfg(windows)]
mod imp {
    use super::*;
    use windows::Win32::Media::Audio::{
        eConsole, eRender, IAudioCaptureClient, IAudioClient, IMMDeviceEnumerator,
        MMDeviceEnumerator, AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_SHAREMODE_SHARED,
        AUDCLNT_STREAMFLAGS_LOOPBACK, WAVEFORMATEX,
    };
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
        COINIT_MULTITHREADED,
    };

    pub fn run(
        stop: &AtomicBool,
        mut on_samples: impl FnMut(&[f32]),
        ready: &std::sync::mpsc::Sender<Result<(), String>>,
    ) -> anyhow::Result<()> {
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
            let result = capture(stop, &mut on_samples, ready);
            CoUninitialize();
            result
        }
    }

    unsafe fn capture(
        stop: &AtomicBool,
        on_samples: &mut dyn FnMut(&[f32]),
        ready: &std::sync::mpsc::Sender<Result<(), String>>,
    ) -> anyhow::Result<()> {
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let device = enumerator.GetDefaultAudioEndpoint(eRender, eConsole)?;
        let client: IAudioClient = device.Activate(CLSCTX_ALL, None)?;
        let fmt_ptr: *mut WAVEFORMATEX = client.GetMixFormat()?;
        let fmt = *fmt_ptr;
        let channels = fmt.nChannels.max(1) as usize;
        let rate = fmt.nSamplesPerSec;
        let bits = fmt.wBitsPerSample;
        let init = client.Initialize(
            AUDCLNT_SHAREMODE_SHARED,
            AUDCLNT_STREAMFLAGS_LOOPBACK,
            10_000_000,
            0,
            fmt_ptr,
            None,
        );
        CoTaskMemFree(Some(fmt_ptr as *const _));
        init?;
        if bits != 32 && bits != 16 {
            anyhow::bail!("nicht unterstütztes Format ({bits} Bit)");
        }
        let capture: IAudioCaptureClient = client.GetService()?;
        if stop.load(Ordering::Acquire) { return Ok(()); }
        client.Start()?;
        if ready.send(Ok(())).is_err() {
            let _ = client.Stop();
            return Ok(());
        }
        log::info!("Loopback gestartet: {rate} Hz, {channels} Kanäle, {bits} Bit");

        let mut resampler = Resampler::new(rate, SAMPLE_RATE);
        let mut mono = Vec::new();
        let mut out = Vec::new();
        while !stop.load(Ordering::SeqCst) {
            std::thread::sleep(std::time::Duration::from_millis(10));
            while !stop.load(Ordering::Acquire) {
                let packet = capture.GetNextPacketSize()?;
                if packet == 0 {
                    break;
                }
                let mut data: *mut u8 = std::ptr::null_mut();
                let mut frames: u32 = 0;
                let mut flags: u32 = 0;
                capture.GetBuffer(&mut data, &mut frames, &mut flags, None, None)?;
                mono.clear();
                let n = frames as usize;
                if flags & (AUDCLNT_BUFFERFLAGS_SILENT.0 as u32) != 0 || data.is_null() {
                    mono.resize(n, 0.0);
                } else if bits == 32 {
                    let s = std::slice::from_raw_parts(data as *const f32, n * channels);
                    for frame in s.chunks(channels) {
                        mono.push(frame.iter().sum::<f32>() / channels as f32);
                    }
                } else {
                    let s = std::slice::from_raw_parts(data as *const i16, n * channels);
                    for frame in s.chunks(channels) {
                        mono.push(
                            frame.iter().map(|&v| v as f32 / 32768.0).sum::<f32>() / channels as f32,
                        );
                    }
                }
                capture.ReleaseBuffer(frames)?;
                out.clear();
                resampler.process(&mono, &mut out);
                if !out.is_empty() {
                    on_samples(&out);
                }
            }
        }
        let _ = client.Stop();
        Ok(())
    }
}

#[cfg(target_os = "macos")]
mod imp {
    use super::*;
    use anyhow::Context;
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

    /// Ein Eingabe-Stream auf dem Ausgabegerät: cpal legt dafür einen Process-Tap
    /// samt Aggregate-Device an. Beim ersten Mal fragt macOS nach der Freigabe
    /// „Nur Systemaudio aufnehmen“ (NSAudioCaptureUsageDescription).
    pub fn run(
        stop: &AtomicBool,
        mut on_samples: impl FnMut(&[f32]) + Send + 'static,
        ready: &std::sync::mpsc::Sender<Result<(), String>>,
    ) -> anyhow::Result<()> {
        let device = cpal::default_host()
            .default_output_device()
            .context("kein Ausgabegerät gefunden")?;
        let config = device.default_output_config()?.config();
        let channels = config.channels.max(1) as usize;
        let rate = config.sample_rate;
        let mut resampler = Resampler::new(rate, SAMPLE_RATE);
        let mut mono = Vec::new();
        let mut out = Vec::new();
        let stream = device
            .build_input_stream::<f32, _, _>(
                config,
                move |data: &[f32], _| {
                    mono.clear();
                    for frame in data.chunks(channels) {
                        mono.push(frame.iter().sum::<f32>() / channels as f32);
                    }
                    out.clear();
                    resampler.process(&mono, &mut out);
                    if !out.is_empty() {
                        on_samples(&out);
                    }
                },
                |e| log::error!("System-Audio: {e}"),
                None,
            )
            .context("Process-Tap nicht verfügbar (ab macOS 14.6, Freigabe nötig)")?;
        if stop.load(Ordering::Acquire) { return Ok(()); }
        stream.play()?;
        if ready.send(Ok(())).is_err() { return Ok(()); }
        log::info!("System-Audio gestartet: {rate} Hz, {channels} Kanäle");
        while !stop.load(Ordering::SeqCst) {
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        drop(stream);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{sync::mpsc, time::Duration};

    #[test]
    fn late_device_is_cancelled_after_timeout() {
        let (resume, wait) = mpsc::channel();
        let (done, result) = mpsc::channel();
        let started = Loopback::start_with(Duration::from_millis(5), move |stop, ready| {
            wait.recv().unwrap();
            done.send((stop.load(Ordering::Acquire), ready.send(Ok(())).is_err())).unwrap();
            Ok(())
        });
        assert!(started.is_err());
        resume.send(()).unwrap();
        assert_eq!(result.recv_timeout(Duration::from_secs(2)).unwrap(), (true, true));
    }
}
