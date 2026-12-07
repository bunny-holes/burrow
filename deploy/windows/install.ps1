# SPDX-FileCopyrightText: (C) 2026 Burrow Devs
# SPDX-License-Identifier: MIT

# Installs the latest Burrow release:
#
#   irm https://github.com/bunny-holes/burrow/releases/latest/download/burrow-install.ps1 | iex
#
# It checks the MSI against the release's sums.txt, then installs the latest Microsoft
# Visual C++ runtime (which the MSI requires) and the MSI with one administrator prompt.

& {
  $ErrorActionPreference = 'Stop'
  $ProgressPreference = 'SilentlyContinue'
  [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12

  $release = Invoke-RestMethod 'https://api.github.com/repos/bunny-holes/burrow/releases/latest'
  $msi = $release.assets | Where-Object name -like '*-win-x64.msi' | Select-Object -First 1
  $sums = $release.assets | Where-Object name -eq 'sums.txt' | Select-Object -First 1
  if (-not $msi -or -not $sums) { throw "Burrow $($release.tag_name) has no Windows installer." }

  $dir = New-Item -ItemType Directory -Force -Path (Join-Path $env:TEMP 'burrow-install')
  $msiPath = Join-Path $dir $msi.name
  $sumsPath = Join-Path $dir 'sums.txt'
  $vcPath = Join-Path $dir 'vc_redist.x64.exe'

  Write-Host "Downloading Burrow $($release.tag_name)..."
  Invoke-WebRequest $msi.browser_download_url -OutFile $msiPath -UseBasicParsing
  Invoke-WebRequest $sums.browser_download_url -OutFile $sumsPath -UseBasicParsing
  Invoke-WebRequest 'https://aka.ms/vc14/vc_redist.x64.exe' -OutFile $vcPath -UseBasicParsing

  $expected = Get-Content $sumsPath | Where-Object { ($_ -split '\s+')[1] -eq $msi.name } | ForEach-Object { ($_ -split '\s+')[0] }
  if (-not $expected -or (Get-FileHash $msiPath -Algorithm SHA256).Hash -ne $expected) {
    throw "$($msi.name) does not match sums.txt."
  }

  # One elevated step for both installers. vc_redist exits 1638 when a newer runtime is installed.
  $setup = @"
`$vc = Start-Process '$vcPath' '/install /quiet /norestart' -Wait -PassThru
if (`$vc.ExitCode -notin 0, 1638, 3010) { exit `$vc.ExitCode }
exit (Start-Process msiexec.exe '/i "$msiPath" /passive /norestart' -Wait -PassThru).ExitCode
"@
  $encoded = [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($setup))
  Write-Host 'Installing...'
  $result = Start-Process powershell.exe "-NoProfile -EncodedCommand $encoded" -Verb RunAs -Wait -PassThru
  if ($result.ExitCode -notin 0, 3010) { throw "Installation failed with exit code $($result.ExitCode)." }

  Remove-Item $dir -Recurse -Force
  Write-Host "Burrow $($release.tag_name) is installed."
  Start-Process (Join-Path $env:ProgramFiles 'Burrow\burrow.exe')
}
