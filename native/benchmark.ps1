param([string]$Exe="$PSScriptRoot\target\release\luma-native.exe")
$ErrorActionPreference='Stop'
$app=Start-Process -FilePath $Exe -ArgumentList '--benchmark-deep' -PassThru
$out=Join-Path $env:TEMP "luma-bench-$($app.Id).json"
$clock=[Diagnostics.Stopwatch]::StartNew()
$peak=0
$privatePeak=0
$finished=$null
$samples=0
while(!$app.HasExited){
 $app.Refresh()
 if($app.HasExited){break}
 $peak=[Math]::Max([long]$peak,$app.PeakWorkingSet64)
 $privatePeak=[Math]::Max([long]$privatePeak,$app.PrivateMemorySize64)
 $samples++
 if($clock.Elapsed.TotalSeconds -lt 2.8){$idle=$app.WorkingSet64}
 if(!$finished -and (Test-Path -LiteralPath $out)){$finished=$clock.Elapsed.TotalSeconds}
 $last=$app.WorkingSet64
 Start-Sleep -Milliseconds 150
}
if(!$finished){throw "Benchmark tidak selesai. Exit code $($app.ExitCode)"}
$r=Get-Content -LiteralPath $out -Raw | ConvertFrom-Json
[PSCustomObject]@{
 Completed=$r.completed
 Status=$r.status
 Rows=$r.items
 ScanSeconds=[math]::Round($finished-3,1)
 IdleMiB=[math]::Round($idle/1MB,1)
 PeakWorkingSetMiB=[math]::Round($peak/1MB,1)
 PeakPrivateSampleMiB=[math]::Round($privatePeak/1MB,1)
 ResultMiB=[math]::Round($last/1MB,1)
 Samples=$samples
} | ConvertTo-Json
