$ErrorActionPreference = 'Stop'
Push-Location -LiteralPath $PSScriptRoot
try {
    $portable = 'E:\SpecForge\DevTools\rust-1.100.1\bin'
    if (Test-Path -LiteralPath "$portable\rustc.exe") { $env:Path = "$portable;" + $env:Path }
    $target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $PSScriptRoot 'target' }
    $bin = Join-Path $target 'release'
    cargo test --offline --locked
    if ($LASTEXITCODE) { throw 'Tests failed' }
    cargo build --release --offline --locked
    if ($LASTEXITCODE) { throw 'Compiler build failed' }
    rustc --edition 2021 src\player.rs -C opt-level=3 -C panic=abort -C strip=symbols -o "$bin\SpecPlayer.exe"
    if ($LASTEXITCODE) { throw 'Player build failed' }
    rustc --edition 2021 src\web.rs --target wasm32-unknown-unknown --crate-type cdylib -C opt-level=3 -C panic=abort -C strip=symbols -o "$bin\specplayer.wasm"
    if ($LASTEXITCODE) { throw 'Install the matching wasm32-unknown-unknown Rust std target.' }
    rustc --edition 2021 src\runner.rs -C opt-level=3 -C panic=abort -C strip=symbols -o "$bin\Voyager.exe"
    if ($LASTEXITCODE) { throw 'Windows runtime build failed' }
    rustc --edition 2021 src\voyager_web.rs --target wasm32-unknown-unknown --crate-type cdylib -C opt-level=3 -C panic=abort -C strip=symbols -o "$bin\voyager.wasm"
    if ($LASTEXITCODE) { throw 'WebAssembly runtime build failed' }
    & "$bin\specforge.exe" --version
} finally {
    Pop-Location
}
