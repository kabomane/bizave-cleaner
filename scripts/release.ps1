# Compile et publie la version portable de Bizave Cleaner pour Windows.
#
#   ./scripts/release.ps1            # compile, assemble, puis publie sur GitHub
#   ./scripts/release.ps1 -NoPublish # compile et assemble seulement (src-tauri/target/portable-release/)
#
# La version vient de src-tauri/tauri.conf.json. La publication pose le tag v<version>,
# le pousse, puis crée la version GitHub avec le zip portable et SHA256SUMS.txt
# (empreintes vérifiées par la mise à jour intégrée).
param(
    [switch]$NoPublish,
    [switch]$SkipMoleFetch
)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

function Step($m) { Write-Host "`n==> $m" -ForegroundColor Cyan }
function Run($exe, [string[]]$argv) {
    & $exe @argv
    if ($LASTEXITCODE -ne 0) { throw "$exe $($argv -join ' ') a échoué (code $LASTEXITCODE)" }
}

$ver = (Get-Content src-tauri/tauri.conf.json -Raw | ConvertFrom-Json).version
$tag = "v$ver"
Step "Bizave Cleaner $ver"

if (-not $NoPublish) {
    if (git status --porcelain) { throw 'Des modifications ne sont pas commitées : commitez-les avant de publier.' }
    if ((git branch --show-current) -ne 'main') { throw 'La publication se fait depuis la branche main.' }
    git fetch --tags --quiet
    if (git tag --list $tag) { throw "Le tag $tag existe déjà : changez la version avant de publier." }
}

if (-not $SkipMoleFetch) {
    Step 'Mole : dernière version officielle (empreinte et signature vérifiées)'
    $before = (Get-Content vendor/mole/PROVENANCE.json -Raw | ConvertFrom-Json).version
    & ./scripts/fetch-mole.ps1
    $after = (Get-Content vendor/mole/PROVENANCE.json -Raw | ConvertFrom-Json).version
    if ($before -eq $after) {
        # Même version : seule la date (et la mise en forme) change, rien à commiter.
        git checkout -- vendor/mole
    } elseif (-not $NoPublish) {
        throw "Mole est passé de $before à $after : commitez vendor/mole puis relancez la publication."
    }
}

Step 'Vérifications'
Run npm @('run', 'typecheck')
Run cargo @('test', '--manifest-path', 'src-tauri/Cargo.toml', '--quiet')

Step 'Compilation (sans installateur)'
Run npm @('run', 'tauri', 'build', '--', '--no-bundle')

Step 'Assemblage de la version portable'
# Le dossier portable/ (tests personnels, avec leurs données) n'est jamais touché :
# tout est assemblé dans src-tauri/target/portable-release/.
$out = Join-Path $root 'src-tauri/target/portable-release'
if (Test-Path $out) {
    # Suppression robuste : un antivirus peut retenir brièvement un fichier.
    for ($i = 0; $i -lt 5 -and (Test-Path $out); $i++) {
        cmd /c rd /s /q "`"$out`"" 2>$null
        if (Test-Path $out) { Start-Sleep -Milliseconds 800 }
    }
    if (Test-Path $out) { throw "Impossible de vider $out (fichier ouvert ?)." }
}
New-Item -ItemType Directory $out | Out-Null
$p = Join-Path $out 'BizaveCleaner'
New-Item -ItemType Directory $p | Out-Null
Copy-Item src-tauri/target/release/bizave-cleaner.exe (Join-Path $p 'Bizave Cleaner.exe')
Copy-Item src-tauri/resources/mole (Join-Path $p 'mole') -Recurse
Remove-Item (Join-Path $p 'mole/README.md') -ErrorAction SilentlyContinue
Set-Content (Join-Path $p '.portable') 'Mode portable : les données sont enregistrées dans le dossier « data » à côté de l''exécutable.' -Encoding utf8
$zip = Join-Path $out "BizaveCleaner-$ver-x64-portable.zip"
Compress-Archive -Path (Get-ChildItem $p -Force).FullName -DestinationPath $zip

Get-ChildItem $out -File -Filter '*.zip' | Sort-Object Name | ForEach-Object {
    "$((Get-FileHash $_.FullName -Algorithm SHA256).Hash.ToLower())  $($_.Name)"
} | Set-Content (Join-Path $out 'SHA256SUMS.txt') -Encoding ascii
Get-Content (Join-Path $out 'SHA256SUMS.txt')

if ($NoPublish) {
    Step "Prêt : $p (à tester) et $out (à publier)"
    return
}

Step "Publication de $tag"
$mole = Get-Content src-tauri/resources/mole/PROVENANCE.json -Raw | ConvertFrom-Json
$notes = @"
Bizave Cleaner $ver pour Windows — moteur Mole $($mole.version) ($($mole.tag)) embarqué.

- ``BizaveCleaner-$ver-x64-portable.zip`` : version portable, sans installation. Décompressez le dossier et lancez « Bizave Cleaner.exe ».
- ``SHA256SUMS.txt`` : empreintes vérifiées par la mise à jour intégrée.
"@
Run git @('tag', '-a', $tag, '-m', "Bizave Cleaner $ver")
Run git @('push', 'origin', 'main', $tag)
Run gh @('release', 'create', $tag, $zip, (Join-Path $out 'SHA256SUMS.txt'), '--title', "Bizave Cleaner $ver", '--notes', $notes, '--verify-tag')
Step "Publié : $tag"
