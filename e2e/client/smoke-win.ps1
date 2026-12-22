# LILITH-R3-02 Windows smoke, run by smoke-win.sh: silent per-user install into <Root>\inst, start on a
# scratch profile (<Root>\profile), supervise, restart, quit, uninstall. One PASS/FAIL line per assertion;
# exit 0 all PASS, 1 any FAIL, 2 refused (a Lilith is already here; nothing touched). Never elevates.
# It ends only processes whose exe is under <Root>\inst. The wizard opens one browser tab per start.
param(
  [Parameter(Mandatory)][string]$Installer, [Parameter(Mandatory)][string]$Root, [string]$Version = '',
  [int]$UpSec = 60, [int]$RestartSec = 20, [int]$QuitSec = 15, [switch]$SkipRestartWait
)
$ErrorActionPreference = 'Stop'
$inst = Join-Path $Root 'inst'; $prof = Join-Path $Root 'profile'
$runKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$unKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Lilith'
$script:bad = 0
function Row([bool]$ok, [string]$what, [string]$more = '') {
  if (-not $ok) { $script:bad++ }
  Write-Output ("{0} {1}{2}" -f $(if ($ok) { 'PASS' } else { 'FAIL' }), $what, $(if ($more) { ": $more" }))
}
function Wait-For([int]$sec, [scriptblock]$test) {
  $end = (Get-Date).AddSeconds($sec)
  do { $r = & $test; if ($r) { return $r }; Start-Sleep -Milliseconds 300 } while ((Get-Date) -lt $end)
  return $null
}
function Ours { @(Get-CimInstance Win32_Process | Where-Object { $_.ExecutablePath -and $_.ExecutablePath.StartsWith("$inst\", 'OrdinalIgnoreCase') }) }
function Kids { @(Ours | Where-Object { $_.Name -eq 'lilithd.exe' }) }
function Http([string]$path) {
  try { [int](Invoke-WebRequest -UseBasicParsing -TimeoutSec 3 "http://127.0.0.1:$script:port$path").StatusCode }
  catch { if ($_.Exception.Response) { [int]$_.Exception.Response.StatusCode } else { 0 } }
}
# What an install could leave behind: Run values (with data) and names in the per-user places.
function Snap {
  foreach ($k in $runKey, ($runKey + 'Once'), $runKey.Replace('HKCU', 'HKLM')) {
    $i = Get-Item $k -ErrorAction SilentlyContinue
    if ($i) { foreach ($n in $i.Property) { "run|$k|$n|$($i.GetValue($n))" } }
  }
  foreach ($k in 'HKCU:\Software', (Split-Path $unKey)) { Get-ChildItem $k -ErrorAction SilentlyContinue | ForEach-Object { "reg|$($_.Name)" } }
  $menu = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs'
  foreach ($d in $env:APPDATA, $env:LOCALAPPDATA, "$env:LOCALAPPDATA\Programs", $menu, [Environment]::GetFolderPath('Desktop')) {
    Get-ChildItem -Force $d -ErrorAction SilentlyContinue | ForEach-Object { "path|$($_.FullName)" }
  }
}
function Stop-Ours { foreach ($p in Ours) { Stop-Process -Id $p.ProcessId -Force -ErrorAction SilentlyContinue } }
function Start-App {
  Start-Process $script:exe -ArgumentList '--profile-dir', "`"$prof`"" -WorkingDirectory $inst -PassThru
}
function Child-Of([int]$app, [int]$not = 0) { Kids | Where-Object { $_.ParentProcessId -eq $app -and $_.ProcessId -ne $not } | Select-Object -First 1 }
function Healthy { $f = Join-Path $prof 'Lilith\site\hearth.port'
  if (Test-Path $f) { $script:port = [int](Get-Content $f -Raw); (Http '/health') -eq 200 } else { $false } }

$who = [Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()
if ($who.IsInRole('Administrators')) { Write-Output 'REFUSED: elevated shell'; exit 2 }
$before = @(Snap)
$found = @($before | Where-Object { ($_ -replace '^run\|(.*?\|[^|]*)\|.*', '$1') -match 'lilith' })
$found += @(Get-Process | Where-Object { $_.Name -match '^lilith' } | ForEach-Object { "process|$($_.Name)|$($_.Id)" })
if ($found.Count -or (Test-Path $inst)) { Write-Output 'REFUSED: a Lilith is already on this Windows user:'; $found; exit 2 }

try {
  # /NS: no shortcuts. /D= must be last and unquoted (NSIS).
  $p = Start-Process $Installer -ArgumentList '/S', '/NS', "/D=$inst" -PassThru; $null = $p.Handle
  $done = $p.WaitForExit(180000)
  if (-not $done) { Stop-Process -Id $p.Id -Force }
  Row ($done -and $p.ExitCode -eq 0) 'silent per-user install' $(if ($done) { "exit $($p.ExitCode)" } else { 'timeout' })
  $un = Get-ItemProperty $unKey -ErrorAction SilentlyContinue
  Row ($un -and (-not $Version -or $un.DisplayVersion -eq $Version)) 'uninstall entry (HKCU) with the version' "$($un.DisplayVersion)"
  $script:exe = Join-Path $inst "$($un.MainBinaryName)"
  if (-not (Test-Path $script:exe -PathType Leaf)) { throw "no app exe in $inst" }

  $env:LILITH_TEST_OFFSCREEN = '1'
  $app = Start-App
  $up = Wait-For $UpSec { Healthy }
  $kid = Child-Of $app.Id
  Row (-not $app.HasExited) 'app process up' "pid $($app.Id)"
  Row ($null -ne $kid) 'lilithd is the app''s child' "pid $($kid.ProcessId)"
  Row ([bool]$up) 'lilithd /health on loopback' "port $($script:port)"
  Row ((Http '/admin/setup') -eq 200) 'setup page answers 200'
  $ips = @(Get-NetTCPConnection -State Listen -OwningProcess ([int]$kid.ProcessId) -ErrorAction SilentlyContinue | ForEach-Object { $_.LocalAddress } | Sort-Object -Unique)
  Row ($ips.Count -and -not ($ips | Where-Object { $_ -notin '127.0.0.1', '::1' })) 'listens on loopback only' "$ips"
  $val = (Get-Item $runKey).GetValue('Lilith')
  Row ("$val" -eq "`"$($script:exe)`"") 'HKCU Run key starts the app at sign-in' $(if ($val) { "$val" } else { 'no value Lilith' })

  if ($kid) { Stop-Process -Id $kid.ProcessId -Force }
  $kid2 = if ($SkipRestartWait) { Child-Of $app.Id $kid.ProcessId } else {
    Wait-For $RestartSec { $k = Child-Of $app.Id $kid.ProcessId; if ($k -and (Healthy)) { $k } } }
  Row ($null -ne $kid2) "killed lilithd comes back within ${RestartSec}s" "pid $($kid2.ProcessId)"

  $app.Refresh(); $asked = (-not $app.HasExited) -and $app.CloseMainWindow()
  $gone = Wait-For $QuitSec { $app.HasExited -and -not @(Kids).Count }
  Row ($asked -and $gone) 'closing the app leaves no lilithd' "close sent $asked, app exited $($app.HasExited), lilithd left $(@(Kids).Count)"
  Stop-Ours

  # The installer ends a running app the hard way before it replaces files; lilithd must not outlive that.
  $app = Start-App
  $null = Wait-For $UpSec { (Healthy) -and (Child-Of $app.Id) }
  $ran = $null -ne (Child-Of $app.Id)
  Stop-Process -Id $app.Id -Force
  $gone = Wait-For $QuitSec { -not @(Kids).Count }
  Row ($ran -and $gone) 'killing the app leaves no lilithd' "started again $ran, lilithd left $(@(Kids).Count)"
} catch { Row $false 'run stopped' "$_" }
finally {
  Stop-Ours; Start-Sleep 1
  $u = Join-Path $inst 'uninstall.exe'
  if (Test-Path $u) { Start-Process $u -ArgumentList '/S'; $null = Wait-For 60 { -not (Test-Path $inst) -and -not (Test-Path $unKey) } }
}
Row (-not (Test-Path $inst)) 'uninstall removes the install folder' "$(@(Get-ChildItem $inst -ErrorAction SilentlyContinue).Name)"
Row (-not (Test-Path $unKey)) 'uninstall removes its registry entry'
$diff = @(Compare-Object $before @(Snap) | ForEach-Object { "$($_.SideIndicator) $($_.InputObject)" })
$run = @($diff | Where-Object { $_ -match '^.. run\|' })
Row (-not $run.Count) 'Run keys are as before' "$run"
$left = @($diff | Where-Object { $_ -match '^=> (reg|path)\|.*lilith' })
# Tauri's uninstaller keeps HKCU\Software\<maker> (the last install folder) unless "delete app data" is ticked.
# It was not there before this run (checked above), so it is ours: note it and remove it.
$kept = 'HKCU:\Software\lilith'
if (Test-Path $kept) { Write-Output 'note: uninstall kept HKCU\Software\lilith (last install folder); removed by this run'; Remove-Item $kept -Recurse }
$left = @($left | Where-Object { $_ -ne '=> reg|HKEY_CURRENT_USER\Software\lilith' })
Row (-not $left.Count) 'nothing else named Lilith left in registry or AppData' "$left"
$diff | Where-Object { $_ -notmatch 'lilith' -and $_ -notmatch ' run\|' } | ForEach-Object { "note: changed meanwhile (not ours): $_" }
Write-Output "smoke-win: $($script:bad) fail"
exit [int]($script:bad -gt 0)
