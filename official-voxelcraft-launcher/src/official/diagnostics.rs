//! Local, bounded capture of known startup facts. Never persist raw streams.
use super::{ancestry, regular};
use anyhow::{Context, Result, ensure};
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ExitStatus};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::Duration;

const HEADER: &str = "Atomic VoxelCraft launch diagnostics v1\n";
pub(super) const REPORT: &str = "atomic-last-launch.log";
const MAX_SCAN: u64 = 512 * 1024;
const MAX_LINE: usize = 2 * 1024;

#[derive(Debug, Default)]
struct StreamFacts {
    fxc_x3500: bool,
    panic: bool,
    no_adapter: bool,
    device_lost: bool,
    shader_error: bool,
    adapter: Option<&'static str>,
    bytes: u64,
    read_error: bool,
}
impl StreamFacts {
    fn observe(&mut self, line: &[u8]) {
        let line = String::from_utf8_lossy(line).to_ascii_lowercase();
        let line = line.trim();
        let mut header = line
            .strip_prefix('[')
            .and_then(|message| message.split_once(']'))
            .map(|(header, message)| (header.split_ascii_whitespace(), message.trim_start()));
        let mut upstream_wgpu = false;
        let mut upstream_panic = line.starts_with("thread 'main'") && line.contains("panicked at");
        if let Some((fields, message)) = header.as_mut() {
            match (fields.next(), fields.next(), fields.next()) {
                (Some("info"), Some("voxelcraft::render"), None) => {
                    if let Some(adapter) = message.strip_prefix("gpu: ") {
                        if adapter.ends_with("(dx12)") {
                            self.adapter = if adapter.contains("microsoft basic render driver") {
                                Some("Microsoft Basic Render Driver (Dx12)")
                            } else if adapter.contains("nvidia") {
                                Some("NVIDIA (Dx12)")
                            } else if adapter.contains("amd") || adapter.contains("radeon") {
                                Some("AMD (Dx12)")
                            } else if adapter.contains("intel") {
                                Some("Intel (Dx12)")
                            } else {
                                Some("Other adapter (Dx12)")
                            };
                        }
                    }
                }
                (Some("error"), Some("voxelcraft::data"), None) => {
                    upstream_panic |= message.starts_with("panicked");
                }
                (Some("error" | "warn"), Some(module), None) => {
                    upstream_wgpu = module == "wgpu" || module.starts_with("wgpu_")
                        || module.starts_with("wgpu::");
                }
                _ => {}
            }
        }
        self.panic |= upstream_panic;
        if upstream_wgpu || upstream_panic {
            self.no_adapter |= line.contains("no suitable gpu adapter");
            self.fxc_x3500 |= line.contains("fxc") && line.contains("x3500")
                && (line.contains("shader") || line.contains("d3dcompile"));
            self.device_lost |= line.contains("dxgi_error_device_removed")
                || line.contains("dxgi_error_device_hung") || line.contains("device lost");
            self.shader_error |= line.contains("shader translation error")
                || line.contains("shader compilation") || line.contains("d3dcompile error");
        }
    }

    fn emit(&self, source: &str, report: &mut String) {
        use std::fmt::Write as _;
        let _ = writeln!(report, "{source}.bytes={}", self.bytes);
        let _ = writeln!(report, "{source}.capture_limited={}", self.bytes > MAX_SCAN);
        let _ = writeln!(report, "{source}.read_error={}", self.read_error);
        if let Some(adapter) = self.adapter { let _ = writeln!(report, "{source}.adapter={adapter}"); }
        let _ = writeln!(report, "{source}.fxc_x3500={}", self.fxc_x3500);
        let _ = writeln!(report, "{source}.shader_error={}", self.shader_error);
        let _ = writeln!(report, "{source}.no_adapter={}", self.no_adapter);
        let _ = writeln!(report, "{source}.device_lost={}", self.device_lost);
        let _ = writeln!(report, "{source}.panic={}", self.panic);
    }
}

// Read both pipes to EOF even after the analysis limit: the child is never
// blocked by a full output pipe, and raw bytes are never written to disk.
fn read_facts(mut stream: impl Read) -> StreamFacts {
    let mut result = StreamFacts::default();
    let mut chunk = [0; 4096];
    let mut line = Vec::with_capacity(MAX_LINE);
    loop {
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                let scan = MAX_SCAN.saturating_sub(result.bytes).min(n as u64) as usize;
                result.bytes = result.bytes.saturating_add(n as u64);
                for &byte in &chunk[..scan] {
                    if byte == b'\n' {
                        result.observe(&line);
                        line.clear();
                    } else if line.len() < MAX_LINE {
                        line.push(byte);
                    }
                }
            }
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(_) => { result.read_error = true; break; }
        }
    }
    if !line.is_empty() { result.observe(&line); }
    result
}

struct PipeFacts {
    recv: Receiver<StreamFacts>,
    result: Option<StreamFacts>,
    done: bool,
}
impl PipeFacts {
    fn drain(name: &str, pipe: Option<impl Read + Send + 'static>) -> Self {
        let (send, recv) = mpsc::channel();
        if let Some(pipe) = pipe {
            let _ = std::thread::Builder::new().name(name.to_owned()).spawn(move || {
                let _ = send.send(read_facts(pipe));
            });
        }
        Self { recv, result: None, done: false }
    }

    fn poll(&mut self) {
        if self.done { return; }
        match self.recv.try_recv() {
            Ok(result) => { self.result = Some(result); self.done = true; }
            Err(TryRecvError::Disconnected) => self.done = true,
            Err(TryRecvError::Empty) => (),
        }
    }
}
pub(super) struct Capture { out: PipeFacts, err: PipeFacts }
impl Capture {
    pub(super) fn attach(child: &mut Child) -> Self {
        Self {
            out: PipeFacts::drain("voxelcraft-stdout", child.stdout.take()),
            err: PipeFacts::drain("voxelcraft-stderr", child.stderr.take()),
        }
    }
    pub(super) fn ready(&mut self) -> bool {
        self.out.poll();
        self.err.poll();
        self.out.done && self.err.done
    }
    pub(super) fn render(&mut self, status: ExitStatus, elapsed: Duration, managed: bool) -> (String, String) {
        self.ready();
        format_exit(status, elapsed, managed, self.out.result.as_ref(), self.err.result.as_ref())
    }
}
fn exit_code(status: ExitStatus) -> String {
    status.code().map(|code| format!("0x{:08X}", code as u32)).unwrap_or_else(|| "unknown".into())
}
fn mode(managed: bool) -> &'static str { if managed { "portable" } else { "existing" } }
fn format_exit(
    status: ExitStatus, elapsed: Duration, managed: bool,
    out: Option<&StreamFacts>, err: Option<&StreamFacts>,
) -> (String, String) {
    use std::fmt::Write as _;
    let code = exit_code(status);
    let mut report = HEADER.to_owned();
    let _ = writeln!(report, "upstream=VoxelCraft 1.11.0\nmode={}\nresult=exit\nexit={code}\nelapsed_ms={}", mode(managed), elapsed.as_millis());
    for (name, facts) in [("stdout", out), ("stderr", err)] {
        let _ = writeln!(report, "{name}.available={}", facts.is_some());
        if let Some(facts) = facts { facts.emit(name, &mut report); }
    }
    let is = |test: fn(&StreamFacts) -> bool| [out, err].into_iter().flatten().any(test);
    let message = if status.success() {
        "Игра закрыта. Можно снова нажать «Играть».".into()
    } else if is(|s| s.fxc_x3500) {
        format!("VoxelCraft не скомпилировал шейдер DX12 (FXC X3500, {code}). Открой «Журнал запуска».")
    } else if is(|s| s.no_adapter) {
        format!("VoxelCraft не нашёл подходящий видеоадаптер ({code}). Открой «Журнал запуска».")
    } else if is(|s| s.device_lost) {
        format!("VoxelCraft потерял доступ к видеоадаптеру ({code}). Открой «Журнал запуска».")
    } else if is(|s| s.shader_error) {
        format!("VoxelCraft сообщил об ошибке компиляции шейдера ({code}). Подробности: voxelcraft.log в папке игры.")
    } else {
        format!("VoxelCraft завершился с кодом {code}. Причина в кратком журнале не определена. Открой voxelcraft.log в папке игры.")
    };
    (report, message)
}

pub(super) fn spawn_error(error: &io::Error, managed: bool) -> String {
    format!("{HEADER}upstream=VoxelCraft 1.11.0\nmode={}\nresult=spawn-error\nos_error={}\n",
        mode(managed), error.raw_os_error().map(|code| code.to_string()).unwrap_or_else(|| "unknown".into()))
}

fn check_report(path: &Path) -> Result<()> {
    regular(path)?;
    let mut header = [0; HEADER.len()];
    File::open(path)?.read_exact(&mut header)?;
    ensure!(header == HEADER.as_bytes(), "Файл журнала не принадлежит Atomic.");
    Ok(())
}
pub(super) fn path_for_open(data: &Path) -> Result<PathBuf> {
    ancestry(data)?;
    let path = data.join(REPORT);
    check_report(&path).context("Журнала ещё нет. Сначала запусти VoxelCraft из этого Atomic.")?;
    Ok(path)
}
pub(super) fn persist(data: &Path, report: &str) -> Result<()> {
    ancestry(data)?;
    let path = data.join(REPORT);
    match fs::symlink_metadata(&path) {
        Ok(_) => check_report(&path)?,
        Err(e) if e.kind() == io::ErrorKind::NotFound => (),
        Err(e) => return Err(e.into()),
    }
    let mut temp = tempfile::NamedTempFile::new_in(data)?;
    temp.write_all(report.as_bytes())?;
    temp.as_file().sync_all()?;
    temp.persist(&path).context("Не удалось сохранить журнал запуска.")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn distinguishes_a_logged_fxc_failure_from_a_fast_fail_code() {
        let dump = b"[INFO  voxelcraft::render] GPU: Microsoft Basic Render Driver (Dx12)\n\
            [ERROR wgpu_core::device::resource] Shader translation error: FXC D3DCompile error: shader(630,13): error X3500\n\
            [ERROR voxelcraft::data] panicked at src/render.rs\n";
        let f = read_facts(&dump[..]);
        assert_eq!(f.adapter, Some("Microsoft Basic Render Driver (Dx12)"));
        assert!(f.fxc_x3500 && f.panic && !f.no_adapter);

        let other = b"[ERROR voxelcraft::data] panicked at src/render.rs: no suitable GPU adapter\n";
        let f = read_facts(&other[..]);
        assert!(f.panic && f.no_adapter && !f.fxc_x3500);
    }

    #[test]
    fn arbitrary_output_cannot_imitate_a_startup_diagnostic() {
        let dump = b"some console text, FXC X3500, NVIDIA (Dx12), sample_secret_credentials\n";
        let f = read_facts(&dump[..]);
        assert!(!f.fxc_x3500 && !f.panic && !f.no_adapter && f.adapter.is_none());
    }

    #[test]
    fn analysis_is_bounded_and_never_serializes_raw_output() {
        let mut data = b"[INFO voxelcraft::render] GPU: NVIDIA GeForce RTX 4060 (Dx12)\n\
            [ERROR voxelcraft::data] panicked at sample_secret: C:\\Users\\some_user\\game\n".to_vec();
        data.resize(MAX_SCAN as usize, b'a');
        data.extend_from_slice(b"\n[ERROR wgpu] Shader translation error FXC X3500\n");
        let f = read_facts(&data[..]);
        assert_eq!(f.bytes, data.len() as u64);
        assert!(f.panic && !f.fxc_x3500);
        let mut output = String::new();
        f.emit("stdout", &mut output);
        assert!(output.contains("stdout.adapter=NVIDIA (Dx12)"));
        assert!(output.contains("stdout.capture_limited=true"));
        assert!(!output.contains("sample_secret") && !output.contains("some_user") && !output.contains("GeForce"));
    }

    #[test]
    fn owned_launch_report_can_update_but_foreign_file_is_preserved() {
        let temp = tempfile::tempdir().unwrap();
        let folder = temp.path();
        let name = folder.join(REPORT);
        fs::write(&name, "foreign file").unwrap();
        assert!(persist(folder, HEADER).is_err());
        assert_eq!(fs::read_to_string(&name).unwrap(),"foreign file");
        fs::remove_file(&name).unwrap();
        persist(folder, &format!("{HEADER}result=exit\n")).unwrap();
        persist(folder, &format!("{HEADER}result=spawn-error\n")).unwrap();
        assert_eq!(path_for_open(folder).unwrap(), name);
        assert!(fs::read_to_string(&name).unwrap().ends_with("result=spawn-error\n"));
    }

    #[cfg(windows)]
    #[test]
    fn exact_windows_fast_fail_is_not_itself_reported_as_fxc() {
        use std::os::windows::process::ExitStatusExt;
        let status = ExitStatus::from_raw(0xC0000409);
        let (report, text) = format_exit(status, Duration::from_millis(32), true, None, None);
        assert!(report.contains("exit=0xC0000409"));
        assert!(!text.contains("FXC"));
        let facts = StreamFacts { fxc_x3500: true, ..Default::default() };
        let (_, text) = format_exit(status, Duration::from_millis(32), true, None, Some(&facts));
        assert!(text.contains("FXC X3500"));
    }
}
