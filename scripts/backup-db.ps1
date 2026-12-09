param(
    [string]$DatabaseUrl = $env:DATABASE_URL,
    [string]$OutputDir = (Join-Path $PSScriptRoot "..\backups"),
    [int]$RetentionDays = 30
)

$ErrorActionPreference = "Stop"

if ([string]::IsNullOrWhiteSpace($DatabaseUrl)) {
    Write-Error "Falta DATABASE_URL. Pásalo con -DatabaseUrl o define `$env:DATABASE_URL antes de ejecutar."
    exit 1
}

if (-not (Get-Command pg_dump -ErrorAction SilentlyContinue)) {
    Write-Error "No se encontró 'pg_dump' en PATH. Instala PostgreSQL 16+ client tools (pg_dump) o usa el workflow de GitHub Actions."
    exit 1
}

New-Item -ItemType Directory -Force -Path $OutputDir | Out-Null

$timestamp = Get-Date -Format "yyyyMMdd_HHmmss"
$backupFile = Join-Path $OutputDir "vertika_$timestamp.dump"

Write-Host "Iniciando backup de PostgreSQL hacia $backupFile ..."
& pg_dump $DatabaseUrl --format=custom --no-owner --no-privileges --file $backupFile
if ($LASTEXITCODE -ne 0) {
    if (Test-Path $backupFile) { Remove-Item $backupFile -Force }
    Write-Error "pg_dump falló con código $LASTEXITCODE"
    exit $LASTEXITCODE
}

$fileInfo = Get-Item $backupFile
if ($fileInfo.Length -le 0) {
    Remove-Item $backupFile -Force
    Write-Error "El archivo de backup quedó vacío; abortando."
    exit 1
}

$sizeKb = [math]::Round($fileInfo.Length / 1KB, 2)
Write-Host "Backup completado correctamente: $($fileInfo.Name) ($sizeKb KB)"

$cutoff = (Get-Date).AddDays(-$RetentionDays)
$expired = Get-ChildItem -Path $OutputDir -Filter "vertika_*.dump" | Where-Object { $_.LastWriteTime -lt $cutoff }
foreach ($old in $expired) {
    Remove-Item $old.FullName -Force
    Write-Host "Backup antiguo eliminado (> $RetentionDays días): $($old.Name)"
}
