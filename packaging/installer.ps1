$ErrorActionPreference = 'Stop'
$metadata = cargo metadata --no-deps --locked --format-version 1 | ConvertFrom-Json
$version = ($metadata.packages | Where-Object name -eq kaleidiskscope).version
if ($version -notmatch '^\d+\.\d+\.\d+$') { throw 'Unexpected package version' }
$compiler = "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe"
& $compiler /Qp "/DVersion=$version" packaging\windows.iss
if ($LASTEXITCODE -ne 0) { throw 'Installer compilation failed' }
