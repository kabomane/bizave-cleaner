<#
.SYNOPSIS
  Récupère la dernière version officielle de Mole pour Windows et la prépare pour l'empaquetage.

.DESCRIPTION
  - Interroge les versions publiées de tw93/Mole et retient la plus récente au format
    « V<x.y.z>-windows » (ou la version demandée avec -Version).
  - Télécharge l'archive mole-<x.y.z>-x64.zip et SHA256SUMS.txt, vérifie l'empreinte.
  - N'extrait que les fichiers d'exécution (mole.ps1, bin/, lib/, VERSION, LICENSE).
  - Exige une signature Authenticode valide de l'éditeur de Mole sur chaque script et exécutable.
  - Écrit PROVENANCE.json (empreinte de chaque fichier), revérifié par l'application avant
    toute exécution du moteur, et copie la licence dans vendor/mole.

.EXAMPLE
  ./scripts/fetch-mole.ps1               # dernière version
  ./scripts/fetch-mole.ps1 -Version 1.48.0
#>
param(
  [ValidatePattern('^(latest|\d+\.\d+\.\d+)$')][string]$Version = 'latest',
  [string]$Repository = 'tw93/Mole',
  [string]$Signer = 'CN=Faberon Technology Limited'
)

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$root = Split-Path -Parent $PSScriptRoot
$dest = Join-Path $root 'src-tauri/resources/mole'
$vendor = Join-Path $root 'vendor/mole'
$work = Join-Path ([System.IO.Path]::GetTempPath()) ('mole-' + [guid]::NewGuid())

$headers = @{ 'User-Agent' = 'bizave-cleaner-build'; 'Accept' = 'application/vnd.github+json' }
if ($env:GITHUB_TOKEN) { $headers['Authorization'] = "Bearer $env:GITHUB_TOKEN" }

try {
  $releases = Invoke-RestMethod -Uri "https://api.github.com/repos/$Repository/releases?per_page=50" -Headers $headers
  $candidates = foreach ($r in $releases) {
    if ($r.draft -or $r.prerelease) { continue }
    if ($r.tag_name -match '^V(\d+\.\d+\.\d+)-windows$') {
      [pscustomobject]@{ Version = [version]$Matches[1]; Text = $Matches[1]; Release = $r }
    }
  }
  if ($Version -ne 'latest') { $candidates = $candidates | Where-Object { $_.Text -eq $Version } }
  $pick = $candidates | Sort-Object Version -Descending | Select-Object -First 1
  if (-not $pick) { throw "Aucune version Windows de Mole trouvée ($Version)." }
  $rel = $pick.Release
  $ver = $pick.Text
  $zipName = "mole-$ver-x64.zip"
  $zipAsset = $rel.assets | Where-Object name -eq $zipName
  $sumAsset = $rel.assets | Where-Object name -eq 'SHA256SUMS.txt'
  if (-not $zipAsset -or -not $sumAsset) { throw "Fichiers attendus absents de $($rel.tag_name)." }

  New-Item -ItemType Directory -Force $work | Out-Null
  $zip = Join-Path $work $zipName
  $sumFile = Join-Path $work 'SHA256SUMS.txt'
  Invoke-WebRequest -UseBasicParsing -Uri $zipAsset.browser_download_url -OutFile $zip -Headers @{ 'User-Agent' = 'bizave-cleaner-build' }
  Invoke-WebRequest -UseBasicParsing -Uri $sumAsset.browser_download_url -OutFile $sumFile -Headers @{ 'User-Agent' = 'bizave-cleaner-build' }
  $sums = Get-Content -LiteralPath $sumFile -Raw
  $expected = $null
  foreach ($line in ($sums -split "`n")) {
    $parts = $line.Trim() -split '\s+'
    if ($parts.Count -ge 2 -and $parts[1].TrimStart('*') -eq $zipName) { $expected = $parts[0].ToLower() }
  }
  if (-not $expected) { throw "Empreinte absente pour $zipName." }
  $actual = (Get-FileHash $zip -Algorithm SHA256).Hash.ToLower()
  if ($actual -ne $expected) { throw "Empreinte différente pour $zipName : $actual" }

  $x = Join-Path $work 'x'
  Expand-Archive -Path $zip -DestinationPath $x

  # Nettoie la destination en conservant le README.
  New-Item -ItemType Directory -Force $dest | Out-Null
  Get-ChildItem $dest -Force | Where-Object { $_.Name -ne 'README.md' } | Remove-Item -Recurse -Force
  foreach ($name in @('mole.ps1', 'VERSION', 'LICENSE', 'appfiles.json', 'bin', 'lib')) {
    $src = Join-Path $x $name
    if (Test-Path $src) { Copy-Item $src -Destination $dest -Recurse -Force }
  }
  if (-not (Test-Path (Join-Path $dest 'mole.ps1'))) { throw 'mole.ps1 absent de l''archive.' }
  Get-ChildItem $dest -Recurse -File -Filter *.go | Remove-Item -Force

  # Signature Authenticode exigée sur chaque script et exécutable.
  $signed = Get-ChildItem $dest -Recurse -File -Include *.ps1, *.psm1, *.exe
  foreach ($f in $signed) {
    $sig = Get-AuthenticodeSignature -LiteralPath $f.FullName
    if ($sig.Status -ne 'Valid' -or -not $sig.SignerCertificate -or $sig.SignerCertificate.Subject -notlike "*$Signer*") {
      throw "Signature non valide : $($f.FullName) ($($sig.Status))"
    }
  }

  $files = [ordered]@{}
  Get-ChildItem $dest -Recurse -File | Where-Object { $_.Name -notin @('README.md', 'PROVENANCE.json') } | Sort-Object FullName | ForEach-Object {
    $relPath = $_.FullName.Substring($dest.Length + 1).Replace('\', '/')
    $files[$relPath] = (Get-FileHash $_.FullName -Algorithm SHA256).Hash.ToLower()
  }

  $prov = [ordered]@{
    source        = 'github-release'
    repository    = "https://github.com/$Repository"
    tag           = $rel.tag_name
    version       = $ver
    archive       = $zipName
    archiveSha256 = $actual
    signer        = $Signer
    fetchedAt     = (Get-Date).ToUniversalTime().ToString('o')
    license       = 'GPL-3.0'
    files         = $files
  }
  $json = $prov | ConvertTo-Json -Depth 5
  [System.IO.File]::WriteAllText((Join-Path $dest 'PROVENANCE.json'), $json, (New-Object System.Text.UTF8Encoding $false))

  New-Item -ItemType Directory -Force $vendor | Out-Null
  Copy-Item (Join-Path $x 'LICENSE') (Join-Path $vendor 'LICENSE') -Force
  [System.IO.File]::WriteAllText((Join-Path $vendor 'PROVENANCE.json'), $json, (New-Object System.Text.UTF8Encoding $false))

  Write-Host "Mole $ver ($($rel.tag_name)) préparé : $($files.Count) fichiers, $($signed.Count) signatures vérifiées."
  if ($env:GITHUB_OUTPUT) { "mole_version=$ver" | Out-File $env:GITHUB_OUTPUT -Append -Encoding utf8 }
}
finally {
  if (Test-Path $work) { Remove-Item $work -Recurse -Force }
}
