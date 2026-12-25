//! Der Stopppunkt liegt am Eingang beider Audioströme, nicht in der ASR-Schleife.
use super::SR;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

#[derive(Default)]
pub struct Meetings {
    active: Mutex<Option<Arc<Session>>>,
}

impl Meetings {
    pub fn is_active(&self) -> bool {
        self.active.lock().unwrap().is_some()
    }

    pub fn active_id(&self) -> Option<String> {
        self.active.lock().unwrap().as_ref().map(|s| s.id.clone())
    }

    pub(super) fn reserve(&self, id: &str) -> Result<Lease<'_>, String> {
        let mut active = self.active.lock().unwrap();
        if active.is_some() { return Err(crate::i18n::tr("Es läuft bereits ein Meeting", "A meeting is already running").into()); }
        let session = Arc::new(Session { id: id.into(), ..Default::default() });
        *active = Some(session.clone());
        Ok(Lease { owner: self, session })
    }

    pub(super) fn stop(&self) -> bool {
        self.active.lock().unwrap().as_ref().is_some_and(|s| s.close())
    }
}

/// Wird auch bei fehlgeschlagenem Start, Thread-Spawn oder vorzeitigem Ende freigegeben.
pub(super) struct Lease<'a> {
    owner: &'a Meetings,
    pub(super) session: Arc<Session>,
}

impl Drop for Lease<'_> {
    fn drop(&mut self) {
        self.session.close();
        let mut active = self.owner.active.lock().unwrap();
        if active.as_ref().is_some_and(|s| Arc::ptr_eq(s, &self.session)) {
            *active = None;
        }
    }
}

#[derive(Default)]
pub(super) struct Session {
    id: String,
    data: Mutex<Buffers>,
    stopped: Condvar,
}

#[derive(Default)]
struct Buffers {
    mic: Vec<f32>,
    system: Vec<f32>,
    end: Option<Instant>,
    overflow: bool,
}

impl Session {
    pub(super) fn push(&self, system: bool, samples: &[f32]) {
        let mut data = self.data.lock().unwrap();
        if data.end.is_some() { return; }
        let buf = if system { &mut data.system } else { &mut data.mic };
        // Auch wenn die Transkription hängt, keine unbegrenzt wachsende Warteschlange.
        if buf.len().saturating_add(samples.len()) > SR * 180 {
            data.overflow = true;
            data.end = Some(Instant::now());
            self.stopped.notify_all();
        } else {
            buf.extend_from_slice(samples);
        }
    }

    fn close(&self) -> bool {
        let mut data = self.data.lock().unwrap();
        if data.end.is_some() { return false; }
        data.end = Some(Instant::now());
        self.stopped.notify_all();
        true
    }

    pub(super) fn closed(&self) -> bool { self.data.lock().unwrap().end.is_some() }

    pub(super) fn wait_for_stop(&self) {
        drop(self.stopped.wait_while(self.data.lock().unwrap(), |b| b.end.is_none()).unwrap());
    }

    pub(super) fn overflowed(&self) -> bool { self.data.lock().unwrap().overflow }

    pub(super) fn take(&self, mic: bool, system: bool, start: Instant, processed: usize) -> (Vec<f32>, Vec<f32>, usize, bool) {
        let (mut data, _) = self.stopped.wait_timeout_while(
            self.data.lock().unwrap(), Duration::from_millis(100), |b| b.end.is_none(),
        ).unwrap();
        let mic_chunk = std::mem::take(&mut data.mic);
        let stopping = data.end.is_some();
        let n = if mic {
            // Auch den letzten zulässigen Systemblock vor dem Stopp noch verarbeiten.
            if stopping && system { mic_chunk.len().max(data.system.len()) } else { mic_chunk.len() }
        } else {
            let elapsed = data.end.unwrap_or_else(Instant::now).saturating_duration_since(start);
            let needed = (elapsed.as_millis() as usize * SR / 1000).saturating_sub(processed);
            if stopping { needed.max(data.system.len()) } else {
                needed.saturating_sub(SR * 3 / 10).max(data.system.len().min(needed))
            }
        };
        let mut sys_chunk = Vec::new();
        if system {
            let buf = &mut data.system;
            if buf.len() > n + SR {
                buf.drain(..buf.len() - n - SR / 4);
            }
            sys_chunk.extend(buf.drain(..buf.len().min(n)));
        }
        (mic_chunk, sys_chunk, n, stopping)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stop_closes_both_inputs_while_transcription_is_blocked() {
        let meetings = Meetings::default();
        let lease = meetings.reserve("one").unwrap();
        let session = &lease.session;
        let start = Instant::now();
        session.push(false, &[0.1]);
        session.push(true, &[0.2]);
        std::thread::scope(|scope| {
            let devices = scope.spawn(|| session.wait_for_stop());
            // Keine Pufferentnahme durch ASR bis nach dem Stoppsignal.
            assert!(meetings.stop());
            assert!(!meetings.stop());
            devices.join().unwrap();
            session.push(false, &[0.7]);
            session.push(true, &[0.8]);
        });
        assert_eq!(session.take(true, true, start, 0), (vec![0.1], vec![0.2], 1, true));
    }

    #[test]
    fn system_only_stops_at_last_accepted_sample() {
        let session = Session::default();
        session.push(true, &[0.2; 1600]);
        session.close();
        session.push(true, &[0.9; 1600]);
        let (_, system, n, stopped) = session.take(false, true, Instant::now(), 0);
        assert!(stopped);
        assert_eq!(n, 1600);
        assert_eq!(system, vec![0.2; 1600]);
    }

    #[test]
    fn overflow_keeps_the_audio_recorded_so_far() {
        let session = Session::default();
        let block = vec![0.1; SR * 60];
        for _ in 0..4 {
            session.push(false, &block);
        }
        assert!(session.overflowed() && session.closed());
        let (mic, _, n, stopped) = session.take(true, false, Instant::now(), 0);
        assert!(stopped);
        assert_eq!((mic.len(), n), (SR * 180, SR * 180));
    }

    #[test]
    fn only_one_concurrent_start_owns_the_stop_handle() {
        let meetings = Meetings::default();
        let barrier = std::sync::Barrier::new(2);
        std::thread::scope(|scope| {
            let attempt = |id| {
                let lease = meetings.reserve(id);
                barrier.wait();
                lease.is_ok()
            };
            let one = scope.spawn(move || attempt("one"));
            let two = scope.spawn(move || attempt("two"));
            assert_ne!(one.join().unwrap(), two.join().unwrap());
        });
        assert!(!meetings.is_active());
        let lease = meetings.reserve("spawn error").unwrap();
        drop(lease); // Wie beim Verwerfen der nicht gestarteten Closure.
        assert!(meetings.reserve("retry").is_ok());
    }
}
