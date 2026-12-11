param(
    [string]$InnoCompiler
)

$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent $PSScriptRoot
$target = 'x86_64-pc-windows-msvc'
$targetDirectory = Join-Path $repo 'target'

if (-not $InnoCompiler) {
    $InnoCompiler = (Get-Command ISCC.exe -ErrorAction SilentlyContinue).Source
    if (-not $InnoCompiler) {
        $InnoCompiler = @(
            (Join-Path $targetDirectory 'installer-tools\Inno\ISCC.exe')
            (Join-Path ${env:ProgramFiles(x86)} 'Inno Setup 6\ISCC.exe')
            (Join-Path $env:LOCALAPPDATA 'Programs\Inno Setup 6\ISCC.exe')
        ) | Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
    }
}
if (-not $InnoCompiler) {
    throw 'Instale o Inno Setup 6 ou informe o caminho do ISCC.exe com -InnoCompiler.'
}
$InnoCompiler = (Resolve-Path -LiteralPath $InnoCompiler).Path

Push-Location -LiteralPath $repo
try {
    $metadata = cargo metadata --locked --no-deps --format-version 1
    if ($LASTEXITCODE -ne 0) { throw 'Não foi possível consultar a versão do SnipHatch.' }
    $package = ($metadata | ConvertFrom-Json).packages | Where-Object name -EQ 'sniphatch'

    # Link the MSVC runtime into the executable so installation needs no redistributable.
    $previousFlags = $env:CARGO_ENCODED_RUSTFLAGS
    try {
        $env:CARGO_ENCODED_RUSTFLAGS = ('-C' + [char]31 + 'target-feature=+crt-static')
        cargo build --release --locked --target $target --target-dir $targetDirectory
        if ($LASTEXITCODE -ne 0) { throw 'Falha na compilação do SnipHatch.' }
    } finally {
        $env:CARGO_ENCODED_RUSTFLAGS = $previousFlags
    }

    & $InnoCompiler "/DAppVersion=$($package.version)" (Join-Path $PSScriptRoot 'SnipHatch.iss')
    if ($LASTEXITCODE -ne 0) { throw 'Falha na compilação do instalador.' }
} finally {
    Pop-Location
}
