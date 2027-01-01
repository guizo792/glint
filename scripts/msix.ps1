# Builds the Microsoft Store package: target\msix\Glint_<version>_x64.msix
# It is unsigned, because the Store signs it. Windows will not install it by double-click.
# Needs the Windows SDK and "npm ci --prefix app/ui".
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot
$stage = "$root\target\msix\stage"
$version = (Get-Content "$root\app\tauri.conf.json" -Raw | ConvertFrom-Json).version + ".0"
$package = "$root\target\msix\Glint_${version}_x64.msix"

$sdk = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\10.*\x64\makeappx.exe" |
    Sort-Object { [version]$_.Directory.Parent.Name } | Select-Object -Last 1
if (-not $sdk) { throw "makeappx.exe not found. Install the Windows SDK." }
$makeappx = $sdk.FullName
$makepri = "$($sdk.DirectoryName)\makepri.exe"

# Call npm and npx as .cmd: their .ps1 versions lose arguments passed on with @args.
function Invoke-Tool($exe) {
    & $exe @args
    if ($LASTEXITCODE) { throw "$exe failed with exit code $LASTEXITCODE" }
}

Push-Location "$root\app"
try {
    Invoke-Tool npm.cmd run build --prefix ui
    Invoke-Tool npx.cmd --prefix ui tauri build --no-bundle
} finally { Pop-Location }

if (Test-Path $stage) { Remove-Item $stage -Recurse -Force }
New-Item -ItemType Directory -Force $stage | Out-Null
Copy-Item "$root\packaging\msix\Assets" $stage -Recurse
$manifest = [IO.File]::ReadAllText("$root\packaging\msix\AppxManifest.xml")
if (-not $manifest.Contains('Version="0.0.0.0"')) { throw "No version placeholder in AppxManifest.xml" }
[IO.File]::WriteAllText("$stage\AppxManifest.xml", $manifest.Replace('Version="0.0.0.0"', "Version=`"$version`""))

# The index that lets Windows choose between logo sizes. Made before the other files are
# copied in, so it does not list the app itself. Without <packaging> it stays in one file.
$config = "$root\target\msix\priconfig.xml"
Invoke-Tool $makepri createconfig /cf $config /dq en-US /o
$xml = [xml](Get-Content $config -Raw)
$split = $xml.SelectSingleNode("/resources/packaging")
if ($split) { [void]$split.ParentNode.RemoveChild($split) }
$xml.Save($config)
Invoke-Tool $makepri new /pr $stage /cf $config /mn "$stage\AppxManifest.xml" /of "$stage\resources.pri" /o

Copy-Item "$root\target\release\glint.exe", "$root\THIRD-PARTY-NOTICES.md" $stage
Invoke-Tool $makeappx pack /d $stage /p $package /o
"Built $package"
