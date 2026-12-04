use super::*;

/// RAM, GPU memory and free space on the base folder's drive, through PowerShell:
/// the app forbids unsafe code, so no Win32 calls here.
pub(crate) fn hardware(base: &Path) -> Hardware {
    let hw = Hardware::default();
    if !cfg!(windows) {
        return hw;
    }
    let drive = base.to_string_lossy();
    let drive = match drive.as_bytes() {
        [letter, b':', ..] => format!("{}:", (*letter as char).to_ascii_uppercase()),
        _ => "C:".to_string(),
    };
    // AdapterRAM is a uint32 and saturates at 4 GB; the driver's registry value has the real size.
    let script = format!(
        "$cs = Get-CimInstance Win32_ComputerSystem; \
         $vc = Get-CimInstance Win32_VideoController | Sort-Object AdapterRAM -Descending | Select-Object -First 1; \
         $vram = $vc.AdapterRAM; \
         $key = Get-ChildItem 'HKLM:\\SYSTEM\\CurrentControlSet\\Control\\Class\\{{4d36e968-e325-11ce-bfc1-08002be10318}}' -ErrorAction SilentlyContinue | \
         Where-Object {{ $_.PSChildName -like '0*' -and (Get-ItemProperty $_.PSPath -ErrorAction SilentlyContinue).DriverDesc -eq $vc.Name }} | \
         Select-Object -First 1; \
         if ($key) {{ $q = (Get-ItemProperty $key.PSPath -ErrorAction SilentlyContinue).'HardwareInformation.qwMemorySize'; if ($q) {{ $vram = $q }} }}; \
         $d = [System.IO.DriveInfo]::new('{drive}\\'); \
         '{{0}}|{{1}}|{{2}}|{{3}}' -f [math]::Round($cs.TotalPhysicalMemory/1GB,1), \
         [math]::Round($vram/1GB,1), $vc.Name, [math]::Round($d.AvailableFreeSpace/1GB,1)"
    );
    let mut cmd = Command::new("powershell.exe");
    cmd.args(["-NoProfile", "-NonInteractive", "-Command", &script]);
    let Ok(out) = hidden(&mut cmd).output() else {
        return hw;
    };
    parse_hardware(&String::from_utf8_lossy(&out.stdout))
}

/// `ram|vram|gpu|free`, with decimal commas on Spanish locales.
pub(crate) fn parse_hardware(text: &str) -> Hardware {
    let mut hw = Hardware::default();
    let mut parts = text.trim().split('|');
    let num = |v: Option<&str>| {
        v.and_then(|v| v.trim().replace(',', ".").parse::<f32>().ok())
            .unwrap_or(0.0)
    };
    hw.ram_gb = num(parts.next());
    hw.vram_gb = num(parts.next());
    hw.gpu = parts.next().unwrap_or_default().trim().to_string();
    hw.free_gb = num(parts.next());
    hw
}

/// `{"cuda":true,"hip":true,"name":"…"}` → ("rocm", name).
pub(crate) fn parse_probe(text: &str) -> (String, String) {
    for line in text.lines().rev() {
        let Ok(v) = serde_json::from_str::<serde_json::Value>(line.trim()) else {
            continue;
        };
        let hip = v["hip"].as_bool().unwrap_or(false);
        let cuda = v["cuda"].as_bool().unwrap_or(false);
        let name = v["name"].as_str().unwrap_or_default().to_string();
        let variant = if hip {
            "rocm"
        } else if cuda {
            "cuda"
        } else {
            "cpu"
        };
        return (variant.to_string(), name);
    }
    ("cpu".to_string(), String::new())
}
