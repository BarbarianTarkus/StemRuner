//! Live CPU, GPU, RAM and VRAM use while the separator modal is open: one hidden
//! PowerShell sample every second and a half, read through a channel by `Stems::poll`.

use std::process::Stdio;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use super::install::hidden;

#[derive(Clone, Copy, Default)]
pub struct Usage {
    /// Percent, 0..=100.
    pub cpu: f32,
    pub gpu: f32,
    /// Gigabytes in use.
    pub ram: f32,
    pub vram: f32,
}

/// Start sampling on a thread; the flag stops it.
pub(crate) fn start() -> (Receiver<Usage>, Arc<AtomicBool>) {
    let stop = Arc::new(AtomicBool::new(false));
    let flag = stop.clone();
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        while !flag.load(Ordering::Relaxed) {
            if let Some(usage) = sample() {
                if tx.send(usage).is_err() {
                    return;
                }
            }
            for _ in 0..8 {
                if flag.load(Ordering::Relaxed) {
                    return;
                }
                std::thread::sleep(Duration::from_millis(190));
            }
        }
    });
    (rx, stop)
}

fn sample() -> Option<Usage> {
    // CIM class names do not depend on the Windows language; Get-Counter paths do.
    let script = concat!(
        "$cpu=(Get-CimInstance Win32_PerfFormattedData_PerfOS_Processor -Filter \"Name='_Total'\").PercentProcessorTime;",
        "$os=Get-CimInstance Win32_OperatingSystem;",
        "$ram=($os.TotalVisibleMemorySize-$os.FreePhysicalMemory)/1MB;",
        "$g=(Get-CimInstance Win32_PerfFormattedData_GPUPerformanceCounters_GPUEngine | Measure-Object -Property UtilizationPercentage -Sum).Sum;",
        "$v=(Get-CimInstance Win32_PerfFormattedData_GPUPerformanceCounters_GPUAdapterMemory | Measure-Object -Property DedicatedUsage -Sum).Sum/1GB;",
        "$f=[cultureinfo]::InvariantCulture;",
        "[string]::Format($f,'{0:F0}|{1:F0}|{2:F1}|{3:F2}',[double]$cpu,[double]$g,[double]$ram,[double]$v)"
    );
    let mut cmd = std::process::Command::new("powershell.exe");
    cmd.args(["-NoProfile", "-NonInteractive", "-Command", script])
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let out = hidden(&mut cmd).output().ok()?;
    parse_line(&String::from_utf8_lossy(&out.stdout))
}

/// `cpu|gpu|ram|vram`, with either comma or dot decimals.
pub(crate) fn parse_line(raw: &str) -> Option<Usage> {
    let line = raw.lines().map(str::trim).find(|l| l.matches('|').count() == 3)?;
    let mut parts = line.split('|').map(|part| {
        part.trim()
            .replace(',', ".")
            .parse::<f32>()
            .ok()
            .filter(|v| v.is_finite())
    });
    let cpu = parts.next()??;
    let gpu = parts.next()??;
    let ram = parts.next()??;
    let vram = parts.next()??;
    Some(Usage {
        cpu: cpu.clamp(0.0, 100.0),
        gpu: gpu.clamp(0.0, 100.0),
        ram: ram.max(0.0),
        vram: vram.max(0.0),
    })
}

#[cfg(test)]
mod tests {
    use super::parse_line;

    #[test]
    fn parses_the_sampler_line_with_commas_or_dots() {
        let u = parse_line("12,5|3|15,1|4,04").unwrap();
        assert_eq!(u.cpu, 12.5);
        assert_eq!(u.gpu, 3.0);
        assert_eq!(u.ram, 15.1);
        assert_eq!(u.vram, 4.04);
        let u = parse_line("noise\r\n41|101|7.5|1.2\r\n").unwrap();
        assert_eq!(u.cpu, 41.0);
        assert_eq!(u.gpu, 100.0);
        assert!(parse_line("").is_none());
        assert!(parse_line("1|2|3").is_none());
    }
}
