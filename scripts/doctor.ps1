# Read-only check of the Rust compiler and Cargo versions.
$ErrorActionPreference = 'Stop'
$rustc = Get-Command rustc -ErrorAction SilentlyContinue
$cargo = Get-Command cargo -ErrorAction SilentlyContinue
if (-not $rustc -or -not $cargo) {
    Write-Host '[missing] rustc and cargo (install with https://rustup.rs)'
    exit 1
}

$versionText = (& rustc --version) -split ' ')[1]
$version = [version](($versionText -split '-')[0])
if ($version -lt [version]'1.96') {
    Write-Host "[missing] rust 1.96+ (found $version)"
    exit 1
}

Write-Host "[ok]      rust $version"
Write-Host "[ok]      $(& cargo --version)"
Write-Host 'Run cargo check to verify target-specific native build prerequisites.'
exit 0
