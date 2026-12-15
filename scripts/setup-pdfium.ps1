param()

$ErrorActionPreference = 'Stop'
if ($env:OS -ne 'Windows_NT' -or $env:PROCESSOR_ARCHITECTURE -ne 'AMD64') {
    throw 'This setup script installs Windows x64 PDFium. Install the matching PDFium 8179 build manually on other architectures.'
}

$repository = Split-Path -Parent $PSScriptRoot
$destination = Join-Path $repository 'native\pdfium'
$temporary = Join-Path ([System.IO.Path]::GetTempPath()) ('selfstudy-pdfium-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $temporary | Out-Null
try {
    $archive = Join-Path $temporary 'pdfium.tgz'
    Invoke-WebRequest -UseBasicParsing `
        -Uri 'https://github.com/bblanchon/pdfium-binaries/releases/download/chromium/8179/pdfium-win-x64.tgz' `
        -OutFile $archive
    $expected = '836a77c9053f624839c66010cddea7b675628a36b8831d2330178bb169d241b6'
    if ((Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash.ToLowerInvariant() -ne $expected) {
        throw 'PDFium archive checksum mismatch; installation aborted.'
    }
    & tar -xzf $archive -C $temporary
    if ($LASTEXITCODE -ne 0) {
        throw 'PDFium archive extraction failed.'
    }
    $library = Join-Path $temporary 'bin\pdfium.dll'
    if (-not (Test-Path -LiteralPath $library -PathType Leaf)) {
        throw 'PDFium archive did not contain bin\pdfium.dll.'
    }
    New-Item -ItemType Directory -Path $destination -Force | Out-Null
    Copy-Item -LiteralPath $library -Destination $destination -Force
    Copy-Item -LiteralPath (Join-Path $temporary 'LICENSE') -Destination $destination -Force
    $licenses = Join-Path $temporary 'licenses'
    if (Test-Path -LiteralPath $licenses -PathType Container) {
        Copy-Item -LiteralPath $licenses -Destination $destination -Recurse -Force
    }
    Write-Output "PDFium 8179 installed in $destination"
    Write-Output 'For desktop development, set PDFIUM_LIBRARY_PATH to the absolute path of pdfium.dll before starting the application.'
} finally {
    Remove-Item -LiteralPath $temporary -Recurse -Force
}
