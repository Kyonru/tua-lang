$ErrorActionPreference = 'Stop'

$archive = Join-Path $env:RUNNER_TEMP 'love-11.5-win64.zip'
$root = Join-Path $env:RUNNER_TEMP 'love'
Invoke-WebRequest https://github.com/love2d/love/releases/download/11.5/love-11.5-win64.zip -OutFile $archive
if ((Get-FileHash $archive -Algorithm SHA256).Hash -ne 'ba6e56be2685e53c817749c4a5007f51137136fe5a3ab64920508babc2e74369') {
    throw 'LÖVE 11.5 Windows archive checksum mismatch'
}
Expand-Archive -LiteralPath $archive -DestinationPath $root
$distribution = Join-Path $root 'love-11.5-win64'

# Hosted runners expose OpenGL 1.1. The qualification driver is external
# to the extracted stock LÖVE distribution and the fused game.
$driverArchive = Join-Path $env:RUNNER_TEMP 'mesa-llvmpipe-x64-25.0.2.zip'
$driverRoot = Join-Path $env:RUNNER_TEMP 'tua-software-gl'
Invoke-WebRequest https://github.com/mmozeiko/build-mesa/releases/download/25.0.2/mesa-llvmpipe-x64-25.0.2.zip -OutFile $driverArchive
if ((Get-FileHash $driverArchive -Algorithm SHA256).Hash -ne '2ee37146815309e7150d83792ba7b3a2f2a1613326710a97bb29ab0700c75db7') {
    throw 'Mesa llvmpipe Windows archive checksum mismatch'
}
Expand-Archive -LiteralPath $driverArchive -DestinationPath $driverRoot
"SDL_OPENGL_LIBRARY=$(Join-Path $driverRoot 'opengl32.dll')" >> $env:GITHUB_ENV
'TUA_TEST_OPENGL_DEVICE=llvmpipe' >> $env:GITHUB_ENV
"TUA_TEST_LOVE_DISTRIBUTION=$distribution" >> $env:GITHUB_ENV
"TUA_LOVE=$(Join-Path $distribution 'lovec.exe')" >> $env:GITHUB_ENV
