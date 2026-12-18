//! Begrenzte, abbrechbare Kindprozesse. Alle Pipes gleichzeitig bedienen, damit
//! weder ein voller Eingabepuffer noch ein volles stderr den Abbruch verhindert.
use anyhow::Context;
use std::process::{ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWriteExt};
use tokio::process::Command;

#[cfg(windows)]
pub struct Job(windows::Win32::Foundation::HANDLE);
#[cfg(windows)]
unsafe impl Send for Job {}

#[cfg(windows)]
impl Job {
    pub fn attach(raw: std::os::windows::io::RawHandle) -> anyhow::Result<Self> {
        use windows::Win32::{Foundation::HANDLE, System::JobObjects::*};
        unsafe {
            let job = Self(CreateJobObjectW(None, None)?);
            let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            SetInformationJobObject(
                job.0, JobObjectExtendedLimitInformation, &info as *const _ as *const _,
                std::mem::size_of_val(&info) as u32,
            )?;
            AssignProcessToJobObject(job.0, HANDLE(raw))?;
            Ok(job)
        }
    }
}

#[cfg(windows)]
impl Drop for Job {
    fn drop(&mut self) {
        unsafe { let _ = windows::Win32::Foundation::CloseHandle(self.0); }
    }
}

#[cfg(unix)]
struct ProcessGroup(libc::pid_t);
#[cfg(unix)]
impl Drop for ProcessGroup {
    fn drop(&mut self) {
        // Ausschließlich die von uns gestartete eigene Prozessgruppe beenden.
        if self.0 > 0 { unsafe { libc::killpg(self.0, libc::SIGKILL); } }
    }
}

async fn drain(mut pipe: impl AsyncRead + Unpin, mut consume: impl FnMut(&[u8]) -> anyhow::Result<()>) -> anyhow::Result<()> {
    let mut buffer = vec![0; 65536];
    loop {
        let n = pipe.read(&mut buffer).await?;
        if n == 0 { return Ok(()); }
        consume(&buffer[..n])?;
    }
}

pub async fn run(
    mut cmd: Command,
    input: &[u8],
    limit: Duration,
    cancel: Option<&AtomicBool>,
    consume: impl FnMut(&[u8]) -> anyhow::Result<()>,
) -> anyhow::Result<(ExitStatus, Vec<u8>)> {
    let deadline = tokio::time::Instant::now() + limit;
    anyhow::ensure!(!cancel.is_some_and(|c| c.load(Ordering::Acquire)), "abgebrochen");
    #[cfg(unix)]
    cmd.process_group(0);
    let mut child = cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped())
        .kill_on_drop(true).spawn().context("Hilfsprogramm konnte nicht gestartet werden")?;
    #[cfg(unix)]
    let mut group = ProcessGroup(child.id().context("Prozess-ID fehlt")? as libc::pid_t);
    #[cfg(windows)]
    let group = Job::attach(child.raw_handle().context("Prozess-Handle fehlt")?)?;
    let mut stdin = child.stdin.take().context("stdin fehlt")?;
    let stdout = child.stdout.take().context("stdout fehlt")?;
    let stderr = child.stderr.take().context("stderr fehlt")?;
    let mut errors = Vec::new();
    let result = {
        let io = async {
            let send = async move {
                stdin.write_all(input).await?;
                stdin.shutdown().await?;
                Ok::<_, anyhow::Error>(())
            };
            tokio::try_join!(send, drain(stdout, consume), drain(stderr, |data| {
                anyhow::ensure!(errors.len() + data.len() <= 512 * 1024, "Zu viele Fehlermeldungen");
                errors.extend_from_slice(data);
                Ok(())
            }))?;
            Ok::<_, anyhow::Error>(child.wait().await?)
        };
        tokio::select! {
            biased;
            _ = tokio::time::sleep_until(deadline) => Err(anyhow::anyhow!("Zeitüberschreitung beim Hilfsprogramm")),
            _ = async {
                if let Some(flag) = cancel {
                    while !flag.load(Ordering::Acquire) { tokio::time::sleep(Duration::from_millis(40)).await; }
                } else { std::future::pending::<()>().await; }
            } => Err(anyhow::anyhow!("abgebrochen")),
            result = io => result,
        }
    };
    if result.is_err() {
        drop(group);
        let _ = child.kill().await;
    } else {
        #[cfg(unix)]
        { group.0 = 0; }
    }
    Ok((result?, errors))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silent_child() {
        if std::env::var_os("WHISPER_BIRD_TEST_CHILD").is_some() {
            std::thread::sleep(Duration::from_secs(30));
        }
    }

    fn silent_command() -> Command {
        let mut cmd = Command::new(std::env::current_exe().unwrap());
        cmd.args(["--exact", "process::tests::silent_child"]).env("WHISPER_BIRD_TEST_CHILD", "1");
        cmd
    }

    #[tokio::test]
    async fn deadline_includes_blocked_stdin() {
        let cmd = silent_command();
        let start = std::time::Instant::now();
        let err = run(cmd, &vec![0; 4 * 1024 * 1024], Duration::from_millis(150), None, |_| Ok(())).await.unwrap_err();
        assert!(err.to_string().contains("Zeitüberschreitung"));
        assert!(start.elapsed() < Duration::from_secs(5));
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn drains_output_while_writing_a_large_prompt() {
        let mut cmd = Command::new("/bin/sh");
        cmd.args(["-c", "dd if=/dev/zero bs=1024 count=512 2>/dev/null; cat"]);
        let prompt = vec![1; 1024 * 1024];
        let mut output = Vec::new();
        let (status, _) = run(cmd, &prompt, Duration::from_secs(5), None, |chunk| {
            output.extend_from_slice(chunk);
            Ok(())
        }).await.unwrap();
        assert!(status.success());
        assert_eq!(&output[512 * 1024..], &prompt);
    }

    #[tokio::test]
    async fn cancellation_interrupts_a_silent_process() {
        let cmd = silent_command();
        let flag = AtomicBool::new(false);
        let (result, _) = tokio::join!(
            run(cmd, &[], Duration::from_secs(10), Some(&flag), |_| Ok(())),
            async { tokio::time::sleep(Duration::from_millis(100)).await; flag.store(true, Ordering::Release); }
        );
        assert_eq!(result.unwrap_err().to_string(), "abgebrochen");
    }
}
