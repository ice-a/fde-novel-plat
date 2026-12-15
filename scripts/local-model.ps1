# Start a local writing model using an installed llama.cpp runtime and GGUF.
param(
    [string]$Server,
    [string]$Model,
    [int]$GpuLayers = 23,
    [int]$Port = 7331
)
$ErrorActionPreference = 'Stop'
$backends = Join-Path $HOME '.lmstudio\extensions\backends'
if (!$Server) {
    $cuda = Get-ChildItem -Path "$backends\llama.cpp-win-x86_64-nvidia-cuda12-avx2-*\llama-server.exe" -ErrorAction SilentlyContinue | Sort-Object LastWriteTime -Descending | Select-Object -First 1
    if ($cuda -and (Get-Command nvidia-smi -ErrorAction SilentlyContinue)) {
        $Server = $cuda.FullName
    } else {
        $Server = (Get-ChildItem -Path "$backends\llama.cpp-win-x86_64-avx2-*\llama-server.exe" -ErrorAction SilentlyContinue | Sort-Object LastWriteTime -Descending | Select-Object -First 1).FullName
        $GpuLayers = 0
    }
}
if (!$Model) {
    $models = @(Get-ChildItem -Path "$HOME\.lmstudio\models" -Recurse -File -Filter '*.gguf' -ErrorAction SilentlyContinue | Where-Object { $_.Name -notmatch 'mmproj' })
    if ($models.Count -ne 1) { throw 'Specify the local GGUF file with -Model.' }
    $Model = $models[0].FullName
}
if (!$Server -or !(Test-Path -LiteralPath $Server -PathType Leaf)) { throw 'Specify llama-server.exe with -Server.' }
if (!(Test-Path -LiteralPath $Model -PathType Leaf)) { throw 'GGUF file not found.' }
$oldPath = $env:PATH
try {
    $env:PATH = "$backends\vendor\win-llama-cuda12-vendor-v2;$oldPath"
    & $Server --host 127.0.0.1 --port $Port --cors-origins 'http://127.0.0.1:7320,http://tauri.localhost,tauri://localhost' --no-cors-credentials --no-webui --no-mmproj --no-warmup --sleep-idle-seconds 600 --reasoning off --parallel 1 --ctx-size 12288 --gpu-layers $GpuLayers --model $Model
    if ($LASTEXITCODE -ne 0) { throw "llama-server exited with $LASTEXITCODE" }
} finally { $env:PATH = $oldPath }

