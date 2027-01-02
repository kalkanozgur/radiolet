# End-to-end check of the real app: playback, stop, search, add, reconnect, memory.
# Plays at 1 % volume with its own data folder. Needs network and node.
# Usage: pwsh -File e2e.ps1 -Exe <radiolet.exe> -Out <empty folder>
param([Parameter(Mandatory)][string]$Exe, [Parameter(Mandatory)][string]$Out)
Add-Type @'
using System; using System.Text; using System.Runtime.InteropServices;
public static class U {
 [DllImport("user32",CharSet=CharSet.Unicode)] public static extern IntPtr FindWindowEx(IntPtr p,IntPtr a,string c,string t);
 [DllImport("user32")] static extern int GetWindowThreadProcessId(IntPtr h,out int p);
 // By process, so a Radiolet the user has open is never touched.
 public static IntPtr Find(int pid,string c){ IntPtr h=IntPtr.Zero; int p; while((h=FindWindowEx(IntPtr.Zero,h,c,null))!=IntPtr.Zero){ GetWindowThreadProcessId(h,out p); if(p==pid) return h; } return IntPtr.Zero; }
 [DllImport("user32")] public static extern bool IsWindowVisible(IntPtr h); [DllImport("user32")] public static extern bool IsWindowEnabled(IntPtr h);
 [DllImport("user32",CharSet=CharSet.Unicode,EntryPoint="SendMessageW")] public static extern IntPtr SendMessageB(IntPtr h,uint m,IntPtr w,StringBuilder l);
 public static string Text(IntPtr h){ var b=new StringBuilder(300); SendMessageB(h,0xD,(IntPtr)300,b); return b.ToString(); }
 [DllImport("user32")] public static extern bool PostMessage(IntPtr h,uint m,IntPtr w,IntPtr l);
 [DllImport("user32",CharSet=CharSet.Unicode)] public static extern IntPtr SendMessage(IntPtr h,uint m,IntPtr w,string l);
 [DllImport("user32")] public static extern bool SetProcessDPIAware(); [DllImport("user32")] public static extern uint GetDpiForSystem();
 [DllImport("user32")] public static extern IntPtr GetDlgItem(IntPtr h,int id);
 [DllImport("user32")] public static extern bool GetWindowRect(IntPtr h,out R r);
 [DllImport("user32")] public static extern bool PrintWindow(IntPtr h,IntPtr dc,uint f);
 public struct R{public int L,T,Rt,B;}
 [DllImport("user32")] static extern IntPtr GetForegroundWindow();
 public static int Front(){ int p; GetWindowThreadProcessId(GetForegroundWindow(),out p); return p; }
}
[ComImport,Guid("BCDE0395-E52F-467C-8E3D-C4579291692E")] class DE{}
[Guid("A95664D2-9614-4F35-A746-DE8DB63617E6"),InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface IDE{int a();int GetDefaultAudioEndpoint(int f,int r,out ID d);}
[Guid("D666063F-1587-4E43-81F1-B948E807363F"),InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface ID{int Activate(ref Guid i,int c,IntPtr p,[MarshalAs(UnmanagedType.IUnknown)]out object o);}
[Guid("77AA99A0-1BD6-484F-8BC7-2C654C9A9B6F"),InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface IM{int a();int b();int GetSessionEnumerator(out IE e);}
[Guid("E2F5BB11-0570-40CA-ACDD-3AA01277DEE8"),InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface IE{int GetCount(out int n);int GetSession(int i,out IC c);}
[Guid("bfb7ff88-7239-4fc9-8fa2-07c950be9c6d"),InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface IC{int a();int b();int c();int d();int e();int f();int g();int h();int i();int j();int k();int GetProcessId(out uint p);}
[Guid("C02216F6-8C67-4B5B-9D00-D008E73E0064"),InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface IP{int GetPeakValue(out float p);}
public static class A{  public static float Peak(uint pid){ ID d; ((IDE)new DE()).GetDefaultAudioEndpoint(0,1,out d); var g=typeof(IM).GUID; object o; d.Activate(ref g,23,IntPtr.Zero,out o); IE e; ((IM)o).GetSessionEnumerator(out e); int n; e.GetCount(out n); float m=0; for(int i=0;i<n;i++){IC c;e.GetSession(i,out c);uint p;c.GetProcessId(out p); if(p==pid){float v;((IP)c).GetPeakValue(out v); m=Math.Max(m,v);}} return m; } }
'@

$null = New-Item -ItemType Directory -Force "$Out\appdata\radiolet"
$Exe = (Copy-Item $Exe "$Out\radiolet-e2e.exe" -PassThru).FullName # Windows lists media sessions by file name
$env:APPDATA = "$Out\appdata"; $list = "$Out\appdata\radiolet\stations.txt"; $log = "$Out\server.log"
Remove-Item $list, $log -ErrorAction SilentlyContinue
Set-Content "$Out\appdata\radiolet\settings.txt" "update_check=0`nlanguage=2`nguide=2" # Turkish, as the checks read it # no release note
$script:failed = 0
[void][U]::SetProcessDPIAware() # else the screenshot is cropped on scaled displays
function Check($name, $ok, $info) { if (-not $ok) { $script:failed++ }; "$(if ($ok) {'PASS'} else {'FAIL'})  $name  $info" }
function Command($window, $id) { [void][U]::PostMessage($window, 0x111, [IntPtr]$id, [IntPtr]0) }
function Peak([double]$sec) { [double]$m = 0; $end = (Get-Date).AddSeconds($sec); while ((Get-Date) -lt $end) { $m = [math]::Max($m, [double][A]::Peak($app.Id)); Start-Sleep -Milliseconds 100 }; $m }
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
function Screenshot($window, $name) {
  $r = New-Object U+R; [void][U]::GetWindowRect($window, [ref]$r)
  $bmp = New-Object Drawing.Bitmap ($r.Rt - $r.L), ($r.B - $r.T); $g = [Drawing.Graphics]::FromImage($bmp); $dc = $g.GetHdc()
  [void][U]::PrintWindow($window, $dc, 2); $g.ReleaseHdc($dc); $bmp.Save("$Out\$name.png")
}
function Tray($event) { [void][U]::PostMessage($main, 0x8000, [IntPtr]1, [IntPtr]$event); Start-Sleep -Milliseconds 600 }
# The card's two lines as one: the song, or "state: station", or "Durdu".
function Status {
  $line = [U]::Text([U]::GetDlgItem($panel, 31)); $state = [U]::Text([U]::GetDlgItem($panel, 34))
  if ($state -match ' · ') { $line } elseif ($state -eq 'Durdu') { $state } else { "${state}: $line" }
}
# Picks the nth entry of a settings menu by keyboard.
function Pick-Item($window, $n) {
  Start-Sleep -Milliseconds 500
  foreach ($key in @(0x28) * $n + 0x0D) { [void][U]::PostMessage($window, 0x100, [IntPtr]$key, [IntPtr]0); Start-Sleep -Milliseconds 100 }
}
# Presses a headset button on the test copy alone; a real key press could reach another player.
function Headset($button) {
  powershell.exe -NoProfile -Command @"
    Add-Type -AssemblyName System.Runtime.WindowsRuntime
    `$type = [Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager,Windows.Media.Control,ContentType=WindowsRuntime]
    `$task = [WindowsRuntimeSystemExtensions].GetMethods() | Where-Object { `$_.ToString() -match 'AsTask\[TResult\]\(Windows.Foundation.IAsyncOperation``1\[TResult\]\)' }
    `$session = `$task.MakeGenericMethod(`$type).Invoke(`$null, @(`$type::RequestAsync())).Result.GetSessions() | Where-Object SourceAppUserModelId -eq 'radiolet-e2e.exe'
    if (`$session) { `$task.MakeGenericMethod([bool]).Invoke(`$null, @(`$session.Try${button}Async())).Result } else { 'no session' }
"@
  Start-Sleep 2
}
# The notifications Windows holds for the app, as XML.
function Toasts {
  # Or the parent reads the UTF-8 below in the OEM code page and no Turkish letter matches.
  [Console]::OutputEncoding = [Text.Encoding]::UTF8
  powershell.exe -NoProfile -Command @"
    [Console]::OutputEncoding = [Text.Encoding]::UTF8
    [void][Windows.UI.Notifications.ToastNotificationManager,Windows.UI.Notifications,ContentType=WindowsRuntime]
    [Windows.UI.Notifications.ToastNotificationManager]::History.GetHistory('Radiolet') | ForEach-Object { `$_.Content.GetXml() }
"@
}
# What the menu of a list's first row copies: 1 the link, 2 the card; the keyboard asks for the menu.
function Copied-Link($window, $id, $item = 1) {
  $rows = [U]::GetDlgItem($window, $id); [void][U]::SendMessage($rows, 0x186, [IntPtr]0, [NullString]::Value)
  Set-Clipboard '-'; [void][U]::PostMessage($window, 0x7B, $rows, [IntPtr]-1); Pick-Item $window $item; Start-Sleep -Milliseconds 500
  "$(Get-Clipboard -Raw)".Trim()
}
# The words with the card and the size of its picture, which is kept to be looked at.
function Copied-Card($window, $id, $name) {
  $words = Copied-Link $window $id 2; $card = [System.Windows.Forms.Clipboard]::GetImage()
  if ($card) { $card.Save("$Out\$name.png"); "$($card.Width)x$($card.Height) $words"; $card.Dispose() } else { "no picture $words" }
}
$clipboard = Get-Clipboard -Raw # put back at the end
function Memory { $app.Refresh(); "$([math]::Round($app.PrivateMemorySize64/1MB,1)) MB private, $([math]::Round($app.WorkingSet64/1MB,1)) MB working set" }

$clip = "$Out\clip.mp3"
curl.exe -s -m 5 -o $clip https://radyo24.radyotvonline.net/radyo24
$server = Start-Process node -ArgumentList "`"$PSScriptRoot\drop-server.js`"", "`"$clip`"", "`"$log`"" -PassThru -WindowStyle Hidden
$app = Start-Process $Exe -PassThru
try {
  Start-Sleep 1
  $main = [U]::Find($app.Id, 'Radiolet'); $search = [U]::Find($app.Id, 'RadioletSearch')
  Check 'windows created' ($main -ne 0 -and $search -ne 0)
  Check 'default list written' (Test-Path $list)
  "info  idle: $(Memory)"
  Command $main 101
  # News stations, so a test run plays no music.
  Set-Content $list "# yorum`n24 Radyo | https://radyo24.radyotvonline.net/radyo24`nCGTN Türk | https://criturk.radyotvonline.net/"
  Command $main 14; Start-Sleep -Milliseconds 500; Command $main 14; Start-Sleep -Milliseconds 500
  foreach ($i in 0..1) { Command $main (1000 + $i); $peak = Peak 4; Check "station $i plays" ($peak -gt 0) "signal $([math]::Round($peak,2)) (before app volume), $(Memory)" }
  $second = Start-Process $Exe -PassThru; Check 'second instance exits' ($second.WaitForExit(3000))

  Command $main 11
  $text = [U]::GetDlgItem($search, 20); $found = [U]::GetDlgItem($search, 21)
  # No Enter: results come while typing.
  [void][U]::SendMessage($text, 0xC, [IntPtr]0, 'trt haber'); Start-Sleep 5
  $count = [int][U]::SendMessage($found, 0x18B, [IntPtr]0, [NullString]::Value); Check 'search finds stations while typing' ($count -gt 0) $count
  function Listed { (Get-Content $list | Where-Object { $_ -match '^[^#].*\|' }).Count }
  $r = New-Object U+R; [void][U]::GetWindowRect($found, [ref]$r); $scale = [U]::GetDpiForSystem() / 96
  function Click-Result($x) { $at = [IntPtr](([int](20 * $scale) -shl 16) -bor [int]$x); [void][U]::PostMessage($found, 0x201, [IntPtr]1, $at); [void][U]::PostMessage($found, 0x202, [IntPtr]0, $at); Start-Sleep -Milliseconds 500 }
  Click-Result (60 * $scale); Check 'a click listens to a result' ((Peak 5) -gt 0); $got = Listed; Check 'without adding it' ($got -eq 2) $got
  Click-Result ($r.Rt - $r.L - 20 * $scale); $got = Listed; Check 'the plus adds it' ($got -eq 3) $got
  # Reopened first: a click elsewhere on the desktop closes it, as it should.
  Command $main 11; Start-Sleep -Milliseconds 400
  Screenshot $search search
  $panel = [U]::Find($app.Id, 'RadioletPanel'); $was = [U]::IsWindowVisible($search); Command $search 2
  function Pages { "search $([U]::IsWindowVisible($search)), panel $([U]::IsWindowVisible($panel))" }
  # Looked at often: both close when another program comes to the front, which the line then names.
  $end = (Get-Date).AddSeconds(3); while (($seen = Pages) -ne 'search False, panel True' -and (Get-Date) -lt $end) { Start-Sleep -Milliseconds 50 }
  $devices = [U]::GetDlgItem($panel, 27)
  Check 'devices button hidden when signed out' ($devices -ne [IntPtr]::Zero -and [U]::IsWindowVisible($panel) -and -not [U]::IsWindowVisible($devices))
  Check 'back returns from search to the panel' ($was -and $seen -eq 'search False, panel True') "search open before: $was; $seen; in front: $((Get-Process -Id ([U]::Front()) -ErrorAction SilentlyContinue).ProcessName)"
  Start-Sleep -Milliseconds 600
  $got = Copied-Link $panel 30; Check 'a station gives its link' ($got -eq 'https://kalkanozgur.github.io/radiolet/#station=24%20Radyo') $got
  $got = Copied-Card $panel 30 card-station; Check 'and its card with the words' ($got -match '^800x420 📻 24 Radyo\r\nhttps://\S+#station=24%20Radyo$') $got

  # The browser starts the exe with a link; the copy that runs already asks about it. 6 is yes, 7 no.
  function Asked($link, $answer) {
    Start-Process $Exe -ArgumentList "`"$link`""; $box = [IntPtr]::Zero
    foreach ($i in 1..30) { Start-Sleep -Milliseconds 100; $box = [U]::Find($app.Id, '#32770'); if ($box -ne 0) { break } }
    $said = [U]::Text([U]::GetDlgItem($box, 0xFFFF)) -replace '\s+', ' '; Screenshot $box "shared-$answer"; Command $box $answer; Start-Sleep -Milliseconds 600; $said
  }
  $before = Status; $got = Asked 'radiolet:#station=24+Radyo' 7; Check 'a shared link asks before it plays' ($got -eq 'Paylaşılan istasyon: 24 Radyo Çalayım mı?' -and (Status) -eq $before) "$got, $before, then $(Status)"
  $got = Asked 'radiolet:#station=TRT%20Haber' 6; Check 'a station that is not in the list is searched after a yes' ($got -match 'Listende yok' -and [U]::IsWindowVisible($search) -and [U]::Text($text) -eq 'TRT Haber') "$got, $([U]::Text($text))"
  Command $search 2; Start-Sleep -Milliseconds 600

  # What the directory suggests may be music, but it is heard at 1 % only.
  $options = [U]::Find($app.Id, 'RadioletSettings'); $rows = [U]::GetDlgItem($options, 50); $settings = "$Out\appdata\radiolet\settings.txt"
  function Row($row) { [void][U]::SendMessage($rows, 0x186, [IntPtr]$row, [NullString]::Value); Command $options 1; Start-Sleep -Milliseconds 400 }
  function Current { @(Get-Content "$Out\appdata\radiolet\state.txt")[1] }
  function Discovered($id) { $before = Current; Command $main $id; foreach ($i in 1..32) { Start-Sleep -Milliseconds 500; if ((Current) -ne $before) { break } }; $now = Current; if ($now -ne $before -and -not (Select-String -Path $list -SimpleMatch $now -Quiet)) { $now } }
  Command $main 23; Start-Sleep -Milliseconds 600; Check 'without suggestions the compass opens the page that offers them' ([U]::IsWindowVisible([U]::GetDlgItem($search, 26))); $got = [U]::Text([U]::GetDlgItem($search, 28)); Check 'and the styles to choose from' ([U]::IsWindowVisible([U]::GetDlgItem($search, 28)) -and $got -eq 'Sevdiğin tarzları seç') $got; Screenshot $search search-styles; Command $search 2; Start-Sleep -Milliseconds 500
  Command $main 15; Start-Sleep -Milliseconds 500; Row 16; $got = (Get-Content $settings) -match '^(smart_next|suggestions)='; Check 'Smart Next turns the listening history on' ("$got" -eq 'suggestions=1 smart_next=1') "$got"; Screenshot $options settings-discovery
  Command $options 2; Start-Sleep -Milliseconds 500; $got = Discovered 23; Check 'the compass plays a station that is not in the list' $got "$got, $(Status)"; Screenshot $panel panel-discovered
  $got = Discovered 17; Check 'next goes on to another suggestion' $got "$got, $(Status)"; Screenshot $panel panel-smart
  function Answers { "$([U]::IsWindowVisible([U]::GetDlgItem($panel, 24))) $([U]::IsWindowVisible([U]::GetDlgItem($panel, 25)))" }
  $got = Answers; Check 'a station outside the list can be kept or refused' ($got -eq 'True True') $got
  $refused = Current; $got = Discovered 25; Check 'refusing goes on and is remembered' ($got -and (Select-String -Path "$Out\appdata\radiolet\unwanted.txt" -SimpleMatch $refused -Quiet)) "$refused, then $got"
  $kept = Current; Command $main 24; Start-Sleep -Milliseconds 500; $got = Answers; Check 'keeping writes it into the list' ($got -eq 'False False' -and (Select-String -Path $list -SimpleMatch $kept -Quiet)) "$kept, buttons $got"
  Command $main 26; Start-Sleep -Milliseconds 500; $off = (Get-Content $settings) -match '^smart_next='; Command $main 26; Start-Sleep -Milliseconds 500; $on = (Get-Content $settings) -match '^smart_next='; Check 'the panel switches Smart Next off and on' ("$off $on" -eq 'smart_next=0 smart_next=1') "$off $on"
  Command $main 15; Start-Sleep -Milliseconds 500; Row 13; $got = (Get-Content $settings) -match '^(smart_next|suggestions)='; Check 'without the history Smart Next is off' ("$got" -eq 'suggestions=0 smart_next=0') "$got"
  $got = [int][U]::SendMessage($rows, 0x18B, [IntPtr]0, [NullString]::Value); Check 'the settings show the refused ones' ($got -in 22, 23) "$got rows"
  [void][U]::SendMessage($rows, 0x186, [IntPtr]21, [NullString]::Value); Start-Sleep -Milliseconds 300; Screenshot $options settings-refused
  # The menu stays open for the next pick; with six marked the seventh is out of reach.
  Command $options 2; Start-Sleep -Milliseconds 400; Command $main 11; Start-Sleep -Milliseconds 300; [void][U]::SendMessage($text, 0xC, [IntPtr]0, ''); Start-Sleep -Milliseconds 700
  [void][U]::PostMessage($search, 0x111, [IntPtr]28, [IntPtr]0); foreach ($i in 1..6) { Pick-Item $search $i }; Start-Sleep -Milliseconds 500
  $menu = [U]::Find($app.Id, '#32768'); if ($menu -ne 0) { Screenshot $menu styles-menu }; Pick-Item $search 7; Start-Sleep -Milliseconds 300; if ([U]::Find($app.Id, '#32768') -ne 0) { [void][U]::PostMessage($search, 0x100, [IntPtr]0x1B, [IntPtr]0) }; Start-Sleep 6
  $styles = [int]("$((Get-Content $settings) -match '^styles=')" -replace '\D'); $got = [Convert]::ToString($styles, 2).Replace('0', '').Length
  Check 'up to six styles are picked' ($got -eq 6 -and (Get-Content $settings) -contains 'next_priority=3') "$got styles"
  $got = [U]::Text([U]::GetDlgItem($search, 23)); Check 'and choose the suggestions' ($got -match '^Sevdiğin tarzlara göre' -and [int][U]::SendMessage($found, 0x18B, [IntPtr]0, [NullString]::Value) -gt 0) $got; Screenshot $search search-chosen
  Command $options 2; Start-Sleep -Milliseconds 400; Command $main 11; Start-Sleep -Milliseconds 300; [void][U]::SendMessage($text, 0xC, [IntPtr]0, 'haber'); Command $search 1; Start-Sleep 8
  Check 'Enter looks for the genre too' ([U]::Text([U]::GetDlgItem($search, 23)) -match 'tıkla') ([U]::Text([U]::GetDlgItem($search, 23))); Screenshot $search search-genre
  Command $search 2; Start-Sleep -Milliseconds 500; Command $main 1000

  $bar = [U]::GetDlgItem($panel, 32); Command $main 150; Start-Sleep -Milliseconds 300
  function Volume { Start-Sleep -Milliseconds 300; [int][U]::SendMessage($bar, 0x400, [IntPtr]0, [NullString]::Value) }
  $wheel = foreach ($step in 120, -120) { [void][U]::PostMessage($bar, 0x20A, [IntPtr]($step * 65536), [IntPtr]0); Volume }
  $keys = foreach ($key in 0x26, 0x28, 0x27, 0x25) { [void][U]::PostMessage($bar, 0x100, [IntPtr]$key, [IntPtr]0); [void][U]::PostMessage($bar, 0x101, [IntPtr]$key, [IntPtr]0); Volume }
  Check 'wheel up, arrow up and right raise the volume' ("$wheel $keys" -eq '52 50 52 50 52 50') "$wheel $keys"
  [void][U]::PostMessage($panel, 0x20A, [IntPtr](120 * 65536), [IntPtr]0); $got = Volume; Check 'wheel works beside the bar' ($got -eq 52) $got
  Command $main 200; [void][U]::PostMessage($panel, 0x20A, [IntPtr](120 * 65536), [IntPtr]0); $got = Volume; Check 'wheel stops at 100' ($got -eq 100) $got
  $r = New-Object U+R; [void][U]::GetWindowRect($bar, [ref]$r); $width = $r.Rt - $r.L; $y = [int](($r.B - $r.T) / 2)
  $clicks = foreach ($part in 0, 0.25, 0.75, 1) { $at = [IntPtr](($y -shl 16) -bor [int](($width - 1) * $part)); [void][U]::PostMessage($bar, 0x201, [IntPtr]1, $at); [void][U]::PostMessage($bar, 0x202, [IntPtr]0, $at); Volume }
  Check 'a click sets the volume there' ($clicks[0] -eq 0 -and [math]::Abs($clicks[1] - 25) -le 4 -and [math]::Abs($clicks[2] - 75) -le 4 -and $clicks[3] -eq 100) "$clicks, label $([U]::Text([U]::GetDlgItem($panel, 33)))"
  $saved = [int](Get-Content "$Out\appdata\radiolet\state.txt")[0]; Check 'volume saved' ($saved -eq 100) $saved
  Command $main 101

  $edit = [U]::Find($app.Id, 'RadioletEdit'); $rows = [U]::GetDlgItem($edit, 47); $name = [U]::GetDlgItem($edit, 40); $url = [U]::GetDlgItem($edit, 41)
  function Names { Start-Sleep -Milliseconds 400; (Get-Content $list | ForEach-Object { ($_ -split ' \| ')[0] }) -join ',' }
  function Pick($row) { [void][U]::SendMessage($rows, 0x186, [IntPtr]$row, [NullString]::Value); Command $edit (65536 + 47); Start-Sleep -Milliseconds 300 }
  Set-Content $list "# yorum`n24 Radyo | https://radyo24.radyotvonline.net/radyo24`n# orta`nCGTN Türk | https://criturk.radyotvonline.net/"
  Command $main 12; Start-Sleep -Milliseconds 600; Check 'pencil opens the editor' ([U]::IsWindowVisible($edit) -and -not [U]::IsWindowVisible($panel))
  Pick 1; Check 'editor shows the station' ([U]::Text($url) -eq 'https://criturk.radyotvonline.net/') ([U]::Text($name)); Screenshot $edit edit
  Command $edit 42; $got = Names; Check 'move up' ($got -eq '# yorum,CGTN Türk,# orta,24 Radyo') $got
  [void][U]::SendMessage($name, 0xC, [IntPtr]0, 'Çin | Haber'); Command $edit 1; $got = Names; Check 'rename' ($got -eq '# yorum,Çin   Haber,# orta,24 Radyo') $got
  Command $edit 44; $got = Names; Check 'delete' ($got -eq '# yorum,# orta,24 Radyo') $got; Screenshot $edit edit-deleted
  Command $edit 1; $got = Names; Check 'save undoes a delete' ($got -eq '# yorum,# orta,24 Radyo,Çin   Haber') $got
  Command $edit 45; Start-Sleep -Milliseconds 200; [void][U]::SendMessage($name, 0xC, [IntPtr]0, 'Kötü'); [void][U]::SendMessage($url, 0xC, [IntPtr]0, 'dosya'); Command $edit 1
  $got = Names; Check 'bad address refused' ($got -eq '# yorum,# orta,24 Radyo,Çin   Haber') ([U]::Text([U]::GetDlgItem($edit, 46)))
  [void][U]::PostMessage($name, 0x100, [IntPtr]0x1B, [IntPtr]0); Start-Sleep -Milliseconds 500; Check 'Esc returns to the panel' ([U]::IsWindowVisible($panel) -and -not [U]::IsWindowVisible($edit))
  $cpu = $app.TotalProcessorTime; Start-Sleep 8; $app.Refresh()
  "info  playing: CPU $([math]::Round(($app.TotalProcessorTime - $cpu).TotalSeconds / 8 * 100, 2)) % of one core, $(Memory)"
  Set-Content $list "Ana | http://127.0.0.1:1/a`n# @group: Gece`nBir | http://127.0.0.1:1/b`nİki | http://127.0.0.1:1/c`n# @group: Haber`nÜç | http://127.0.0.1:1/d"
  Command $main 12; Start-Sleep -Milliseconds 500; Pick 1; Command $edit 42; $got = Names; Check 'a station does not leave its group upwards' ($got -eq 'Ana,# @group: Gece,Bir,İki,# @group: Haber,Üç') $got
  Command $edit 43; $got = Names; Check 'it moves inside the group' ($got -eq 'Ana,# @group: Gece,İki,Bir,# @group: Haber,Üç') $got; Screenshot $edit edit-groups
  [void][U]::PostMessage($name, 0x100, [IntPtr]0x1B, [IntPtr]0); Start-Sleep -Milliseconds 500; $all = [U]::GetDlgItem($panel, 30); Command $main 1002
  $got = foreach ($id in 19, 19, 17) { Start-Sleep -Milliseconds 400; Command $panel $id; Start-Sleep -Milliseconds 400; [int][U]::SendMessage($all, 0x188, [IntPtr]0, [NullString]::Value) }
  Check 'previous and next stay in the group' ("$got" -eq '1 2 1') "rows $got"; Screenshot $panel panel-groups
  Command $main 13; Check 'quits cleanly' ($app.WaitForExit(4000) -and $app.ExitCode -eq 0)

  Set-Content $list ("Drop | http://127.0.0.1:18099/drop`nLive | http://127.0.0.1:18099/live`nDead | http://127.0.0.1:1/x`n" + (1..12 | ForEach-Object { "Uzun listede çok uzun adlı istasyon $_ | http://127.0.0.1:1/$_`n" }) + "Titled | http://127.0.0.1:18099/titled`n")
  $file = "$Out\appdata\radiolet\settings.txt"; Set-Content $file ((Get-Content $file) -replace 'guide=2', 'guide=0')
  $app = Start-Process $Exe -PassThru; Start-Sleep 1; $main = [U]::Find($app.Id, 'Radiolet')
  Command $main 1000; Start-Sleep 20
  Command $main 1001; $peak = Peak 5; Command $main 10; Start-Sleep 3
  $lines = Get-Content $log; $lines | ForEach-Object { "info  server $_" }
  Check 'reconnects after a drop' (@($lines -match 'open /drop').Count -ge 2)
  Check 'live plays' ($peak -gt 0)
  Check 'stop closes the stream' (@($lines -match 'open /live').Count -eq @($lines -match 'close /live').Count)
  Check 'silent after stop' ((Peak 1) -eq 0)
  $panel = [U]::Find($app.Id, 'RadioletPanel'); $rows = [U]::GetDlgItem($panel, 30)
  $options = [U]::Find($app.Id, 'RadioletSettings')
  Tray 0x202; Check 'new texts of the guide come in the place of the panel' ([U]::IsWindowVisible($options) -and -not [U]::IsWindowVisible($panel)); Screenshot $options guide-once
  Command $options 2; Start-Sleep -Milliseconds 400; Check 'and its arrow leads to the panel' ([U]::IsWindowVisible($panel) -and -not [U]::IsWindowVisible($options)); Command $panel 2; Start-Sleep -Milliseconds 500
  Tray 0x202; Check 'left click opens the panel' ([U]::IsWindowVisible($panel)) "status: $(Status)"
  Check 'panel lists stations' ([int][U]::SendMessage($rows, 0x18B, [IntPtr]0, [NullString]::Value) -eq 16)
  Tray 0x205; Start-Sleep 2; Check 'right click plays the last station' ((Status) -eq 'Çalıyor: Live') (Status); Screenshot $panel panel-playing
  $got = foreach ($button in 'Pause', 'Pause', 'Play', 'TogglePlayPause', 'TogglePlayPause') { $answer = Headset $button; "$(Status) ($answer)" }
  Check 'headset button stops and plays' (($got -join ', ') -eq 'Durdu (True), Durdu (True), Çalıyor: Live (True), Durdu (True), Çalıyor: Live (True)') ($got -join ', ')
  $got = foreach ($button in 'SkipNext', 'SkipPrevious') { $answer = Headset $button; "$(Status) ($answer)" }
  Check 'headset changes the station' (($got -join ', ') -eq 'Bağlanıyor: Dead (True), Çalıyor: Live (True)') ($got -join ', ')
  $got = foreach ($id in 19, 19, 17, 17) { Command $panel $id; Start-Sleep -Milliseconds 400; [int][U]::SendMessage($rows, 0x188, [IntPtr]0, [NullString]::Value) }
  Check 'previous and next go around the list' ("$got" -eq '0 15 0 1') "rows $got"
  Start-Sleep 2; Check 'and play that station' ((Status) -eq 'Çalıyor: Live') (Status)
  [void][U]::PostMessage($rows, 0x100, [IntPtr]0x28, [IntPtr]0); Start-Sleep 1; Check 'arrow key only selects' ((Status) -eq 'Çalıyor: Live')
  $at = [IntPtr]((20 -shl 16) -bor 60); [void][U]::PostMessage($rows, 0x201, [IntPtr]1, $at); [void][U]::PostMessage($rows, 0x202, [IntPtr]0, $at); Start-Sleep -Milliseconds 800
  Check 'clicking a row plays it' ((Status) -match 'Drop') (Status)
  Command $main 1002; Start-Sleep 2; Check 'dead station shows connecting' ((Status) -eq 'Bağlanıyor: Dead') (Status)
$seen = foreach ($i in 1..10) {
    Screenshot $panel panel-connecting; $shot = [Drawing.Image]::FromFile("$Out\panel-connecting.png")
    # Logo area, top left: count clearly orange and clearly green pixels.
    $orange = 0; $green = 0
    foreach ($x in 0..[int]($shot.Width / 9)) { foreach ($y in 0..[int]($shot.Height / 14)) { $c = $shot.GetPixel($x, $y); if ($c.R -gt 150 -and $c.B -lt 90) { $orange++ }; if ($c.G -gt 110 -and $c.R -lt 90) { $green++ } } }
    $shot.Dispose(); if ($orange -gt $green) { 'orange' } else { 'green' }; Start-Sleep -Milliseconds 130
  }
  Check 'connecting is orange' ($seen -notcontains 'green') ($seen -join ' ')
  Start-Sleep 13; Check 'then says there is no connection' ((Status) -eq 'Bağlantı yok: Dead') (Status); Screenshot $panel panel-lost
  Command $main 101
  Command $main 1015; Start-Sleep 3; Screenshot $panel panel-scrolling
  Start-Sleep 2; Check 'song title shows in the panel' ((Status) -eq 'Şarkı & 1') (Status)
  $marks = Get-Content "$Out\appdata\radiolet\songs.txt" -Raw; Check 'titled station is marked as sending song names' ($marks -match '/titled\t1') $marks
  Check 'a station without titles is marked too' ($marks -match '/live\t0') $marks
  Check 'and its artist on the line below' ([U]::Text([U]::GetDlgItem($panel, 39)) -match 'sanatçı topluluğu$')
  $heart = [U]::GetDlgItem($panel, 22); Check 'the song can be looked up and has its heart' ([U]::IsWindowEnabled([U]::GetDlgItem($panel, 16)) -and [U]::IsWindowVisible($heart)); Screenshot $panel panel-song
  $got = foreach ($i in 1, 2) { Command $main 22; Start-Sleep -Milliseconds 400; "$([U]::Text($heart)) $(@(Get-Content "$Out\appdata\radiolet\favorites.txt" -ErrorAction Ignore).Count)" }
  Check 'the heart adds the song and takes it out' (($got -join ', ') -eq 'Favorilerden çıkar 1, Favorilere ekle 0') ($got -join ', ')
  Command $panel 2; $told = ''; foreach ($i in 1..15) { Start-Sleep 1; $told = "$(Toasts)"; if ($told -match 'Şarkı &amp; 2') { break } }
  Check 'a new song is told to Windows' ($told -match 'Şarkı &amp; 2') $told
  Tray 0x202; Screenshot $panel panel-rested
  Command $main 21; Start-Sleep 1; $history = [U]::Find($app.Id, 'RadioletHistory'); Check 'history opens' ([U]::IsWindowVisible($history)); Screenshot $history history
  $got = Copied-Link $history 60; Check 'a song gives its link' ($got -match '^https://kalkanozgur\.github\.io/radiolet/#song=\S+%20%26%20\d+$') $got
  $got = Copied-Card $history 60 card-song; Check 'and its card names the station too' ($got -match '^800x420 🎵 .+ & \d+\r\n📻 .+\r\nhttps://\S+#song=\S+$') $got
  Command $history 66; Start-Sleep -Milliseconds 300; Check 'the tab of the station opens' (-not [U]::IsWindowVisible([U]::GetDlgItem($history, 61))); Screenshot $history history-on-air; Command $history 63; Start-Sleep -Milliseconds 300
  $spotify = [U]::GetDlgItem($history, 65); Command $history 64; Start-Sleep -Milliseconds 300; $empty = [U]::IsWindowVisible($spotify); Command $main 22; Command $history 63; Start-Sleep -Milliseconds 300; Command $history 64; Start-Sleep -Milliseconds 300
  Check 'favorites can go to Spotify once there are any' (-not $empty -and [U]::IsWindowVisible($spotify)); Screenshot $history history-favorites; Command $main 22; Command $history 63; Start-Sleep -Milliseconds 300
  [void][U]::PostMessage($history, 0x111, [IntPtr]2, [IntPtr]0); Start-Sleep -Milliseconds 600

  $options = [U]::Find($app.Id, 'RadioletSettings'); $rows = [U]::GetDlgItem($options, 50); $file = "$Out\appdata\radiolet\settings.txt"
  function Setting($key) { Start-Sleep -Milliseconds 300; if ((Get-Content $file -Raw) -match "$key=(\d+)") { $Matches[1] } }
  function Choose($row) { [void][U]::SendMessage($rows, 0x186, [IntPtr]$row, [NullString]::Value); Command $options 1 }
  Command $main 15; Start-Sleep -Milliseconds 600; Check 'gear opens the settings' ([U]::IsWindowVisible($options)); Screenshot $options settings
  $scale = [U]::GetDpiForSystem() / 96; $at = [IntPtr](([int](60 * $scale) -shl 16) -bor 60)
  $got = foreach ($i in 1, 2) { [void][U]::PostMessage($rows, 0x201, [IntPtr]1, $at); [void][U]::PostMessage($rows, 0x202, [IntPtr]0, $at); Start-Sleep 1; Setting play_on_open }
  Check 'clicking a row twice turns it on and off' ("$got" -eq '1 0') "$got"
  Choose 8; Pick-Item $options 4; $got = Setting buffer; Check 'buffer changes' ($got -eq 3) $got
  Choose 7; Pick-Item $options 3; $got = Setting right_click; Check 'right click changes' ($got -eq 2) $got
  Command $options 2; Start-Sleep -Milliseconds 300; Tray 0x205; Check 'right click plays the next station' ((Status) -match 'Drop') (Status)
  Command $panel 18; Start-Sleep 4; Screenshot $panel panel-muted; Check 'the speaker on the panel mutes' ((Status) -eq 'Sessiz: Drop' -or (Status) -match 'Bağlanıyor') (Status); Command $main 18
  Command $main 15; Start-Sleep -Milliseconds 400; Choose 6; Pick-Item $options 2; $got = "$(Setting left_click) $(Setting right_click)"; Check 'one click always opens the panel' ($got -eq '1 0') $got
  Command $options 51; Start-Sleep -Milliseconds 300; Check 'about page' ([int][U]::SendMessage($rows, 0x18B, [IntPtr]0, [NullString]::Value) -eq 8); Screenshot $options about; Choose 2; Start-Sleep -Milliseconds 300; Check 'the guide opens from About' ([int][U]::SendMessage($rows, 0x18B, [IntPtr]0, [NullString]::Value) -eq 10); Screenshot $options guide; Command $options 2; Start-Sleep -Milliseconds 300; Check 'and goes back to it' ([int][U]::SendMessage($rows, 0x18B, [IntPtr]0, [NullString]::Value) -eq 8)
  Set-Clipboard '-'; Choose 1; Start-Sleep -Milliseconds 500; $got = "$(Get-Clipboard -Raw)".Trim(); Check 'about page copies the link of the version' ($got -match '/releases/tag/(v\d|dev$)') $got
  Command $options 2; Start-Sleep -Milliseconds 300
  $got = @(Get-Content "$Out\appdata\radiolet\loudness.txt" -ErrorAction SilentlyContinue) -match '^-\d+(\.\d)?\t\d+\t0\thttp'; Check 'the stations heard are measured' ($got.Count -gt 0) "$got"
  $songs = "$Out\appdata\radiolet\history.txt"; Choose 11; $got = Setting song_history; $still = Test-Path $songs; Choose 11; Check 'the history stays when it is switched off' ($got -eq 0 -and $still) "$got $still"
  Choose 12; Pick-Item $options 1; Start-Sleep -Milliseconds 300; Check 'and is deleted after a yes' (-not (Test-Path $songs))
  Choose 9; $got = Setting even_loudness; Check 'the loudness is left alone when asked' ($got -eq 0) $got
  Command $options 2; Start-Sleep -Milliseconds 300

  Command $main 1001; Start-Sleep -Milliseconds 300; Command $main 101; Command $main 1003; Start-Sleep -Milliseconds 300; Command $main 107
  $bar = [U]::GetDlgItem($panel, 32); $got = foreach ($row in 1001, 1003) { Command $main $row; Start-Sleep -Milliseconds 500; [int][U]::SendMessage($bar, 0x400, [IntPtr]0, [NullString]::Value) }
  Check 'every station keeps its volume' ("$got" -eq '1 7') "$got"
  [void][U]::PostMessage($panel, 0x20A, [IntPtr](120 -shl 16), [IntPtr]0); Start-Sleep -Milliseconds 300
  $got = foreach ($row in 1001, 1003) { Command $main $row; Start-Sleep -Milliseconds 500; [int][U]::SendMessage($bar, 0x400, [IntPtr]0, [NullString]::Value) }
  Check 'and keeps what the wheel set' ("$got" -eq '1 9') "$got"
  # The bar as it is on the screen against a full redraw, which PrintWindow asks for.
  # A song notification still on the screen would cover the bar.
  powershell.exe -NoProfile -Command "[void][Windows.UI.Notifications.ToastNotificationManager,Windows.UI.Notifications,ContentType=WindowsRuntime]; [Windows.UI.Notifications.ToastNotificationManager]::History.Clear('Radiolet')"
  Start-Sleep 2
  if (-not [U]::IsWindowVisible($panel)) { Command $main 14; Start-Sleep -Milliseconds 500 }
  $r = New-Object U+R; [void][U]::GetWindowRect($bar, [ref]$r); $size = New-Object Drawing.Size ($r.Rt - $r.L), ($r.B - $r.T)
  $wrong = foreach ($volume in 80, 10) {
    Command $main (100 + $volume); Start-Sleep -Milliseconds 500
    $seen, $full = 1..2 | ForEach-Object { New-Object Drawing.Bitmap $size.Width, $size.Height }
    $g = [Drawing.Graphics]::FromImage($seen); $g.CopyFromScreen($r.L, $r.T, 0, 0, $size)
    $g = [Drawing.Graphics]::FromImage($full); $dc = $g.GetHdc(); [void][U]::PrintWindow($bar, $dc, 2); $g.ReleaseHdc($dc)
    $n = 0; foreach ($x in 0..($size.Width - 1)) { foreach ($y in 0..($size.Height - 1)) { if ($seen.GetPixel($x, $y) -ne $full.GetPixel($x, $y)) { $n++ } } }
    if ($n) { $seen.Save("$Out\volume-$volume-screen.png"); $full.Save("$Out\volume-$volume-redrawn.png") }
    $n
  }
  Check 'the volume bar is redrawn whole' ("$wrong" -eq '0 0') "$wrong pixels differ"
  Command $main 10; Start-Sleep 1; Check 'right click stops' ((Status) -eq 'Durdu') (Status)
  # Fast, mixed commands: a message that lands while the player is busy once closed the app.
  $random = New-Object Random 7; foreach ($i in 1..80) { Command $main @(1000, 1001, 1002, 1015, 10, 17, 18, 14, 15, 12, 11, 101)[$random.Next(12)]; Start-Sleep -Milliseconds $random.Next(5, 200) }
  Check 'survives fast mixed commands' (-not $app.HasExited)
  Command $main 13; Check 'quits cleanly again' ($app.WaitForExit(4000))
} catch {
  # A script that stopped half way has not passed.
  "FAIL  the test stopped: $_ $($_.InvocationInfo.PositionMessage)"; $script:failed++
} finally {
  if ($clipboard) { Set-Clipboard $clipboard }
  foreach ($p in $app, $server) { if ($p -and -not $p.HasExited) { Stop-Process -Id $p.Id } }
}
"$script:failed failed"; exit $script:failed
