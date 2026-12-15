$env:Path = [Environment]::GetEnvironmentVariable('Path','Machine') + ';' + [Environment]::GetEnvironmentVariable('Path','User')
New-Item -ItemType Directory -Force bench-out | Out-Null
foreach ($r in 'femtovg','software','skia') {
  $sw = [Diagnostics.Stopwatch]::StartNew()
  cargo build --release --features $r --target-dir "target-$r" 2>&1 | Out-File "bench-out\build-$r.log"
  $sw.Stop()
  $exe = "target-$r\release\s2-slint-table.exe"
  $size = if (Test-Path $exe) { (Get-Item $exe).Length } else { -1 }
  "$r build_s=$([math]::Round($sw.Elapsed.TotalSeconds,1)) exe_bytes=$size" | Add-Content bench-out\build-times.txt
  if (Test-Path $exe) { Copy-Item $exe "bench-out\s2-$r.exe" -Force }
}
