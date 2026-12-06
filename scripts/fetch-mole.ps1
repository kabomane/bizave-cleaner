<#
.SYNOPSIS
  Récupère une version épinglée de Mole CLI (branche windows) et la prépare pour l'empaquetage.

.DESCRIPTION
  - Clone le dépôt amont, se place sur le commit demandé et vérifie qu'il correspond exactement.
  - Copie les fichiers d'exécution dans src-tauri/resources/mole (embarqués par l'installateur).
  - Calcule l'empreinte SHA-256 de chaque fichier et écrit PROVENANCE.json, vérifié par
    l'application avant toute exécution du moteur.
  - Copie la licence amont dans vendor/mole/LICENSE.

  Aucune branche mouvante n'est utilisée : le commit est obligatoire.
  Les outils natifs Go de Mole ne sont pas compilés par ce script : consultez la documentation
  amont (install.ps1) et compilez-les avant d'exécuter ce script si vous en avez besoin.

.EXAMPLE
  ./scripts/fetch-mole.ps1 -Commit 0123456789abcdef0123456789abcdef01234567
#>
param(
  [Parameter(Mandatory = $true)][ValidatePattern('^[0-9a-f]{40}$')][string]$Commit,
  [string]$Repository = 'https://github.com/tw93/Mole.git',
  [string]$Branch = 'windows'
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$dest = Join-Path $root 'src-tauri/resources/mole'
$vendor = Join-Path $root 'vendor/mole'
$work = Join-Path ([System.IO.Path]::GetTempPath()) ("mole-" + [guid]::NewGuid())

try {
  git clone --quiet --branch $Branch --single-branch $Repository $work
  git -C $work checkout --quiet $Commit
  $head = (git -C $work rev-parse HEAD).Trim()
  if ($head -ne $Commit) { throw "Commit inattendu : $head" }

  # Nettoie la destination en conservant le README.
  Get-ChildItem $dest -Force | Where-Object { $_.Name -ne 'README.md' } | Remove-Item -Recurse -Force

  $exclude = @('.git', '.github', '.claude', 'tests', 'docs', 'packaging', 'scripts')
  Get-ChildItem $work -Force | Where-Object { $exclude -notcontains $_.Name -and $_.Name -notlike 'README*' } |
    ForEach-Object { Copy-Item $_.FullName -Destination $dest -Recurse -Force }

  $files = [ordered]@{}
  Get-ChildItem $dest -Recurse -File | Where-Object { $_.Name -notin @('README.md', 'PROVENANCE.json') } | Sort-Object FullName | ForEach-Object {
    $rel = $_.FullName.Substring($dest.Length + 1).Replace('\', '/')
    $files[$rel] = (Get-FileHash $_.FullName -Algorithm SHA256).Hash.ToLower()
  }

  $prov = [ordered]@{
    repository = $Repository
    branch     = $Branch
    commit     = $Commit
    fetchedAt  = (Get-Date).ToUniversalTime().ToString('o')
    license    = 'GPL-3.0'
    files      = $files
  }
  $prov | ConvertTo-Json -Depth 5 | Set-Content (Join-Path $dest 'PROVENANCE.json') -Encoding utf8

  New-Item -ItemType Directory -Force $vendor | Out-Null
  Copy-Item (Join-Path $work 'LICENSE') (Join-Path $vendor 'LICENSE') -Force
  $prov | ConvertTo-Json -Depth 5 | Set-Content (Join-Path $vendor 'PROVENANCE.json') -Encoding utf8

  Write-Host "Mole $Commit préparé : $($files.Count) fichiers épinglés."
}
finally {
  if (Test-Path $work) { Remove-Item $work -Recurse -Force }
}
