# Watches the Radiolet the user has open, from outside, until enough hours are recorded.
# Every minute: memory, CPU, handles, threads. In between: silences, exits, crashes, sleep.
# Start: pwsh -File soak.ps1 -Install   (a scheduled task brings it back after a restart, and
#        removes itself at the end)      Stop early: -Remove      Result so far: -Report
param([switch]$Install, [switch]$Remove, [switch]$Report, [double]$Hours = 8,
  [string]$Exe = [IO.Path]::GetFullPath("$PSScriptRoot\..\target\release\radiolet.exe"),
  [string]$Out = [IO.Path]::GetFullPath("$PSScriptRoot\..\..\research\measurements\soak.local.csv"))
$task = 'Radiolet soak test'; $log = $Out -replace '\.csv$', '.log'
$inv = [Globalization.CultureInfo]::InvariantCulture
function Log($text) { Add-Content $log "$(Get-Date -Format 'yyyy-MM-dd HH:mm:ss') $text" -Encoding utf8 }
function Rows { if (Test-Path $Out) { @(Import-Csv $Out) } else { @() } }
# Only minutes with sound count towards the hours; the others are still recorded.
function Heard($row) { [int]$row.heard_pct -ge 50 }

if ($Remove) {
  Unregister-ScheduledTask $task -Confirm:$false
  # Stopping the task leaves its hidden window's child running.
  Get-CimInstance Win32_Process -Filter "ProcessId <> $PID" | Where-Object { $_.CommandLine -like "*-File*soak.ps1*$Out*" -and $_.Name -in 'pwsh.exe', 'powershell.exe' } | ForEach-Object { Stop-Process -Id $_.ProcessId }
  return
}
if ($Install) {
  if ((Rows).Count) { throw "Move the earlier recording away first: $Out" }
  # By time, not at logon: that needs no administrator, and also covers a watcher that died.
  $action = New-ScheduledTaskAction -Execute "$env:SystemRoot\System32\conhost.exe" -Argument "--headless `"$((Get-Process -Id $PID).Path)`" -NoProfile -ExecutionPolicy Bypass -File `"$PSCommandPath`" -Hours $($Hours.ToString($inv)) -Exe `"$Exe`" -Out `"$Out`""
  $trigger = New-ScheduledTaskTrigger -Once -At (Get-Date) -RepetitionInterval (New-TimeSpan -Minutes 5) -RepetitionDuration (New-TimeSpan -Days 14)
  $settings = New-ScheduledTaskSettingsSet -MultipleInstances IgnoreNew -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -StartWhenAvailable -ExecutionTimeLimit ([TimeSpan]::Zero)
  $null = Register-ScheduledTask $task -Action $action -Trigger $trigger -Settings $settings -Description 'Radiolet uzun süre ölçümü; bitince kendini siler' -ErrorAction Stop
  Start-ScheduledTask $task; return
}
if ($Report) {
  $rows = Rows; "$(@($rows | Where-Object { Heard $_ }).Count) çalan dakika / $($Hours * 60), kayıtlı $($rows.Count)"
  foreach ($run in $rows | Group-Object pid, started) {
    "--- $($run.Name), $($run.Count) dk"
    foreach ($name in 'private_mb', 'cpu_pct', 'handles', 'threads') {
      $values = @($run.Group | ForEach-Object { [double]::Parse($_.$name, $inv) }); $n = [math]::Min(10, $values.Count)
      $first = ($values[0..($n - 1)] | Measure-Object -Average).Average; $last = ($values[-$n..-1] | Measure-Object -Average).Average
      '{0,-11} ilk {1:n1}  son {2:n1}  en çok {3:n1}' -f $name, $first, $last, ($values | Measure-Object -Maximum).Maximum
    }
  }
  if (Test-Path $log) { '--- olaylar'; Get-Content $log }
  return
}

Add-Type @'
using System; using System.Runtime.InteropServices;
[ComImport,Guid("BCDE0395-E52F-467C-8E3D-C4579291692E")] class DE{}
[Guid("A95664D2-9614-4F35-A746-DE8DB63617E6"),InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface IDE{int a();int GetDefaultAudioEndpoint(int f,int r,out ID d);}
[Guid("D666063F-1587-4E43-81F1-B948E807363F"),InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface ID{int Activate(ref Guid i,int c,IntPtr p,[MarshalAs(UnmanagedType.IUnknown)]out object o);}
[Guid("77AA99A0-1BD6-484F-8BC7-2C654C9A9B6F"),InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface IM{int a();int b();int GetSessionEnumerator(out IE e);}
[Guid("E2F5BB11-0570-40CA-ACDD-3AA01277DEE8"),InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface IE{int GetCount(out int n);int GetSession(int i,out IC c);}
[Guid("bfb7ff88-7239-4fc9-8fa2-07c950be9c6d"),InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface IC{int GetState(out int s);int b();int c();int d();int e();int f();int g();int h();int i();int j();int k();int GetProcessId(out uint p);}
[Guid("C02216F6-8C67-4B5B-9D00-D008E73E0064"),InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface IP{int GetPeakValue(out float p);}
public static class A{
 // Loudest signal of the process before its volume, or -1 without an active audio session.
 public static float Peak(uint pid){ ID d; ((IDE)new DE()).GetDefaultAudioEndpoint(0,1,out d); var g=typeof(IM).GUID; object o; d.Activate(ref g,23,IntPtr.Zero,out o); IE e; ((IM)o).GetSessionEnumerator(out e); int n; e.GetCount(out n); float m=-1;
  for(int i=0;i<n;i++){IC c;e.GetSession(i,out c);uint p;c.GetProcessId(out p);int s;c.GetState(out s); if(p==pid&&s==1){float v;((IP)c).GetPeakValue(out v); m=Math.Max(m,v);}} return m; } }
'@
$null = New-Item -ItemType Directory -Force (Split-Path $Out)
$done = @(Rows | Where-Object { Heard $_ }).Count; Log "izleme başladı, kayıtlı $done dk"
$app = $null; $tick = Get-Date
while ($done -lt $Hours * 60) {
  Start-Sleep -Milliseconds 400
  $now = Get-Date
  if (($now - $tick).TotalSeconds -gt 30) { Log "bilgisayar uyudu veya dondu: $([int]($now - $tick).TotalSeconds) sn"; $quiet = $null; $minute = $null }
  $tick = $now
  if ($app -and $app.HasExited) {
    Start-Sleep 5; $tick = Get-Date # Windows writes the crash record a little later
    $crash = Get-WinEvent -FilterHashtable @{ LogName = 'Application'; ProviderName = 'Application Error'; StartTime = $now.AddMinutes(-1) } -ErrorAction SilentlyContinue | Where-Object Message -match 'radiolet\.exe'
    Log "Radiolet kapandı$(if ($crash) { ', ÇÖKME kaydı var' }) (pid $($app.Id))"; $app = $null
  }
  if (-not $app) {
    $app = Get-Process radiolet -ErrorAction SilentlyContinue | Where-Object Path -eq $Exe | Select-Object -First 1
    if (-not $app) { Start-Sleep 5; $tick = Get-Date; continue }
    $null = $app.Handle; $quiet = $null; $minute = $null; Log "Radiolet izleniyor (pid $($app.Id), açılış $($app.StartTime.ToString('MM-dd HH:mm')))"
  }
  try { $peak = [A]::Peak($app.Id) } catch { $peak = -1 } # no audio device
  if ($peak -gt 0) {
    if ($quiet -and ($now - $quiet).TotalSeconds -ge 2) { Log ("sessizlik {0:n1} sn, {1:HH:mm:ss} başladı{2}" -f ($now - $quiet).TotalSeconds, $quiet, $(if ($closed) { ' (ses oturumu kapandı: durdurma, kanal değişimi veya yeniden bağlanma)' })) }
    $quiet = $null; $closed = $false; $heard++
  } else { if (-not $quiet) { $quiet = $now }; if ($peak -lt 0) { $closed = $true } }
  $polls++
  if (-not $minute) { $minute = $now; $cpu = $app.TotalProcessorTime; $heard = 0; $polls = 0; continue }
  $span = ($now - $minute).TotalSeconds
  if ($span -ge 60) {
    $app.Refresh(); if ($app.HasExited) { continue }
    $row = [pscustomobject]@{
      time = $now.ToString('yyyy-MM-dd HH:mm:ss'); pid = $app.Id; started = $app.StartTime.ToString('yyyy-MM-dd HH:mm:ss')
      private_mb = ($app.PrivateMemorySize64 / 1MB).ToString('0.0', $inv); working_mb = ($app.WorkingSet64 / 1MB).ToString('0.0', $inv)
      cpu_pct = (($app.TotalProcessorTime - $cpu).TotalSeconds / $span * 100).ToString('0.00', $inv)
      handles = $app.HandleCount; threads = $app.Threads.Count; heard_pct = [int]($heard / $polls * 100)
    }
    $row | Export-Csv $Out -Append -NoTypeInformation -Encoding utf8
    if (Heard $row) { $done++ }
    $minute = $now; $cpu = $app.TotalProcessorTime; $heard = 0; $polls = 0
  }
}
Log "bitti: $done dk"
Unregister-ScheduledTask $task -Confirm:$false -ErrorAction SilentlyContinue
