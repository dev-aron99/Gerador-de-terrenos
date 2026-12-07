$llvmRoot = "C:\Program Files\Rust stable LLVM 1.100"
if (Test-Path "$llvmRoot\bin") {
    $env:PATH = "$llvmRoot\bin;$llvmRoot\lib\rustlib\x86_64-pc-windows-gnullvm\bin;$llvmRoot\lib\rustlib\x86_64-pc-windows-gnullvm\bin\gcc-ld;$env:PATH"
}

Write-Host "Iniciando TerraForge MC Backend (Rust :8080) e Frontend (Vite :5173)..." -ForegroundColor Cyan

$backendJob = Start-Process -FilePath "powershell" -ArgumentList "-NoExit", "-Command", "cd '$PSScriptRoot\backend'; `$env:PATH = '$env:PATH'; cargo run --release" -PassThru
$frontendJob = Start-Process -FilePath "powershell" -ArgumentList "-NoExit", "-Command", "cd '$PSScriptRoot\frontend'; npm run dev" -PassThru

Write-Host "Acesse o Editor 3D em: http://localhost:5173" -ForegroundColor Green
Write-Host "Backend PID: $($backendJob.Id) | Frontend PID: $($frontendJob.Id)"
