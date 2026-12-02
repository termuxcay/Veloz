$ErrorActionPreference = "Stop"
$base = "http://127.0.0.1:8181"

$ok = $false
for ($i = 0; $i -lt 60; $i++) {
  try { Invoke-RestMethod "$base/api/health" -TimeoutSec 10 | Out-Null; $ok = $true; break }
  catch { Start-Sleep -Milliseconds 500 }
}
if (-not $ok) { Write-Output "SERVER DOWN"; exit 1 }

$health = Invoke-RestMethod "$base/api/health"
Write-Output ("HEALTH: " + ($health | ConvertTo-Json -Compress))

$d = Invoke-RestMethod "$base/api/detect?url=https://youtu.be/dQw4w9WgXcQ"
Write-Output ("DETECT: platform=" + $d.platform.id + " type=" + $d.content_type + " supported=" + $d.supported)

$d2 = Invoke-RestMethod "$base/api/detect?url=https://www.instagram.com/reel/ABC123/"
Write-Output ("DETECT2: platform=" + $d2.platform.id + " type=" + $d2.content_type)

$extractBody = @{ url = "https://www.youtube.com/watch?v=dQw4w9WgXcQ" } | ConvertTo-Json
$m = Invoke-RestMethod -Uri "$base/api/extract" -Method Post -ContentType "application/json" -Body $extractBody -TimeoutSec 90
Write-Output ("EXTRACT: title=" + $m.title + " duration=" + $m.duration + " formats=" + $m.formats.Count + " source=" + $m.source)
$m.formats | ForEach-Object { Write-Output ("  fmt " + $_.id + " | " + $_.label + " | " + $_.ext) }

$dl = Invoke-RestMethod -Uri "$base/api/download" -Method Post -ContentType "application/json" -Body (@{url=$m.url; format_id="audio:mp3:128"} | ConvertTo-Json)
Write-Output ("JOB: " + $dl.id)

$final = $null
for ($i = 0; $i -lt 120; $i++) {
  $j = Invoke-RestMethod "$base/api/jobs/$($dl.id)"
  if ($j.status -in @("done","failed","canceled")) { $final = $j; break }
  if ($j.status -eq "running" -and $j.progress) {
    $p = $j.progress
    Write-Output ("  running: pct=" + $p.percent + " bytes=" + $p.downloaded + " speed=" + $p.speed_bps)
  }
  Start-Sleep -Seconds 1
}
if (-not $final) { Write-Output "TIMEOUT no job"; exit 1 }
Write-Output ("FINAL: " + $final.status + " error=" + $final.error)
if ($final.status -ne "done") { exit 1 }

$f = $final.files[0]
Write-Output ("FILE: " + $f.name + " " + $f.size + " bytes -> " + $f.url)
# nome com [] quebra o provider do PowerShell - sanitiza o caminho de saida
$safe = ($f.name -replace '[\[\]\*\?<>|":/\\]', '_')
$out = Join-Path $env:TEMP ("veloz-test-" + $safe)
Invoke-WebRequest -Uri ($base + $f.url) -OutFile $out
$got = (Get-Item $out).Length
Write-Output ("DOWNLOADED: $got bytes (esperado $($f.size))")
if ($got -ne $f.size) { Write-Output "SIZE MISMATCH"; exit 1 }

# erro controlado: link invalido
try {
  Invoke-RestMethod -Uri "$base/api/extract" -Method Post -ContentType "application/json" -Body '{"url":"javascript:alert(1)"}'
  Write-Output "ERRO: deveria ter rejeitado javascript:"
  exit 1
} catch {
  $resp = $_.Exception.Response.StatusCode.value__
  Write-Output ("INVALID URL -> HTTP " + $resp + " (esperado 400)")
}

Write-Output "SMOKE OK"

