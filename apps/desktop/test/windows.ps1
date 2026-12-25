# Installs, opens, uses and removes the Windows app the way a person would: by the names on the buttons.
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Windows.Forms, System.Drawing
New-Item -ItemType Directory -Force pictures | Out-Null
$A = [System.Windows.Automation.AutomationElement]; $Under = [System.Windows.Automation.TreeScope]::Descendants
function Picture($name) {
  $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds; $p = New-Object System.Drawing.Bitmap $b.Width, $b.Height
  [System.Drawing.Graphics]::FromImage($p).CopyFromScreen($b.Location, [System.Drawing.Point]::Empty, $b.Size); $p.Save("$PWD\pictures\$name.png")
}
function Names($window) { $window.FindAll($Under, [System.Windows.Automation.Condition]::TrueCondition) | ForEach-Object { $_.Current.Name } | Where-Object { $_ } }
function Wait-Name($process, $like, $seconds = 60) {
  $end = (Get-Date).AddSeconds($seconds); $seen = @()
  while ((Get-Date) -lt $end) {
    $process.Refresh(); if ($process.HasExited) { Picture "gone"; throw "The app closed by itself with $($process.ExitCode)" }
    if ($process.MainWindowHandle -ne 0) {
      $window = $A::FromHandle($process.MainWindowHandle)
      foreach ($e in $window.FindAll($Under, [System.Windows.Automation.Condition]::TrueCondition)) { if ($e.Current.Name -like $like) { return $e } }
      $seen = Names $window
    }
    Start-Sleep -Milliseconds 500
  }
  Picture "missing"; throw "Nothing on the screen is called '$like'. There is: $($seen | Select-Object -First 80 | Out-String)"
}
$setup = (Get-ChildItem got\*setup.exe)[0].FullName
Start-Process $setup -ArgumentList '/S' -Wait
$app = "$env:LOCALAPPDATA\Isocratic\Isocratic.exe"
if (-not (Test-Path $app)) { throw 'The installer left no app' }
"Installed: $((Get-Item $app).VersionInfo.FileVersion)"

# The first page, then the example with its fourteen runs.
$p = Start-Process $app -PassThru
$button = Wait-Name $p 'Try the demo*'; Start-Sleep 3; Picture '1-first-page'
$button.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
[void](Wait-Name $p '*Filter coffee*'); [void](Wait-Name $p '*Caffeine*'); Start-Sleep 3; Picture '2-demo'
'The example opens: the runs and the compounds are on the screen'
[void]$p.CloseMainWindow(); if (-not $p.WaitForExit(15000)) { Picture 'not-closing'; $p.Kill(); throw 'The app did not close' }

# A project made by the command line, opened as a double-click does.
Expand-Archive got\isocratic-cli-windows.zip -DestinationPath cli
& cli\isocratic.exe save demo "$PWD\Kaffee und Tee, Größe 2.isocratic"; if ($LASTEXITCODE) { throw 'The command line could not save' }
Start-Process "$PWD\Kaffee und Tee, Größe 2.isocratic"; Start-Sleep 5
$p = Get-Process Isocratic | Where-Object { $_.MainWindowHandle -ne 0 } | Select-Object -First 1
if (-not $p) { throw 'A double-click on a project opened nothing' }
[void](Wait-Name $p '*Filter coffee*'); Start-Sleep 3; Picture '3-project'
if (Names ($A::FromHandle($p.MainWindowHandle)) | Where-Object { $_ -like 'Careful with*' }) { throw 'A project nobody changed is called changed' }
'A double-click on a project opens it'
[void]$p.CloseMainWindow(); [void]$p.WaitForExit(15000); Get-Process Isocratic -ErrorAction SilentlyContinue | Stop-Process

Start-Process "$env:LOCALAPPDATA\Isocratic\uninstall.exe" -ArgumentList '/S' -Wait; Start-Sleep 5
if (Test-Path $app) { throw 'The app is still there after removing it' }
'Removed again'
