# Signing key stays with the current Windows user, protected by DPAPI.
param([switch]$Init, [string]$Exe)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Security
$root = Split-Path $PSScriptRoot -Parent
$public = Join-Path $root 'apps/desktop/src-tauri/update-public.hex'
$dir = Join-Path $env:LOCALAPPDATA 'AuraRelease'
$path = Join-Path $dir 'ed25519.dpapi'
if ($Init) {
    if ((Test-Path $path) -or (Test-Path $public)) { throw 'Signing key already exists' }
    $pair = node -e "const k=require('node:crypto').generateKeyPairSync('ed25519');console.log(JSON.stringify({priv:k.privateKey.export({type:'pkcs8',format:'der'}).toString('base64'),pub:k.publicKey.export({type:'spki',format:'der'}).subarray(-32).toString('hex')}))" | ConvertFrom-Json
    if ($pair.pub -notmatch '^[a-f0-9]{64}$') { throw 'Key generation failed' }
    New-Item -ItemType Directory -Force $dir | Out-Null
    $sealed = [Security.Cryptography.ProtectedData]::Protect([Convert]::FromBase64String($pair.priv),$null,'CurrentUser')
    [IO.File]::WriteAllBytes($path,$sealed)
    [IO.File]::WriteAllText($public,$pair.pub)
    return
}
$exePath = (Resolve-Path -LiteralPath $Exe).Path
$version = (Get-Content (Join-Path $root 'package.json') -Raw | ConvertFrom-Json).version
if ((Get-Item $exePath).VersionInfo.ProductVersion -ne $version) { throw 'Wrong version' }
$key = [Security.Cryptography.ProtectedData]::Unprotect([IO.File]::ReadAllBytes($path),$null,'CurrentUser')
$sha = (Get-FileHash $exePath -Algorithm SHA256).Hash.ToLowerInvariant()
$msg = "AuraLauncher/windows-x64/$version/$sha"
$sig = [Convert]::ToBase64String($key) | node -e "const c=require('node:crypto'),k=c.createPrivateKey({key:Buffer.from(require('fs').readFileSync(0,'utf8').trim(),'base64'),type:'pkcs8',format:'der'});if(c.createPublicKey(k).export({format:'der',type:'spki'}).subarray(-32).toString('hex')!==process.argv[2])throw Error('wrong signing key');console.log(c.sign(null,Buffer.from(process.argv[1]),k).toString('hex'))" $msg ([IO.File]::ReadAllText($public).Trim())
if ($sig -notmatch '^[a-f0-9]{128}$') { throw 'Signing failed' }
@{version=$version;sha256=$sha;signature=$sig} | ConvertTo-Json | Set-Content -Encoding ascii (Join-Path (Split-Path $exePath -Parent) 'AuraLauncher-update.json')
