# Builds the Windows reader and its installer, windows/dist/mhtml-windows-setup.exe.
#
#   pwsh windows/build.ps1              # x64 and Arm64, as released
#   pwsh windows/build.ps1 -Arch x64    # without the Arm64 build tools
#
# Needs Rust (rustup target add aarch64-pc-windows-msvc for Arm64) and Inno Setup 6.
param(
    [ValidateSet('x64', 'arm64')]
    [string[]]$Arch = @('x64', 'arm64')
)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true

$version = (Select-String -Path "$PSScriptRoot/../Cargo.toml" -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
$targets = @{ x64 = 'x86_64-pc-windows-msvc'; arm64 = 'aarch64-pc-windows-msvc' }
foreach ($name in $Arch) {
    cargo build --release --locked --manifest-path "$PSScriptRoot/Cargo.toml" --target $targets[$name]
}

$iscc = (Get-Command iscc -ErrorAction SilentlyContinue).Source ?? "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe"
$options = @("/DVersion=$version", "/O$PSScriptRoot\dist", '/Qp')
if ($Arch -contains 'arm64') { $options += '/DArm64' }
& $iscc @options "$PSScriptRoot\installer\mhtml.iss"

$setup = "$PSScriptRoot\dist\mhtml-windows-setup.exe"
$hash = (Get-FileHash $setup -Algorithm SHA256).Hash.ToLower()
Set-Content "$setup.sha256" "$hash  mhtml-windows-setup.exe`n" -NoNewline
"$setup ($([math]::Round((Get-Item $setup).Length / 1MB, 1)) MB)"
