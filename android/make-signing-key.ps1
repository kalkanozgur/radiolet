# Run once. Makes the key that signs every release APK, stores it in the repository's secrets and
# keeps a copy in ~\radiolet-signing. Back that folder up: without it no update can be published.
param([string]$Keytool = 'E:\Android\jdk\bin\keytool.exe')
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true

$folder = Join-Path $HOME 'radiolet-signing'
$store = Join-Path $folder 'radiolet.jks'
$secret = Join-Path $folder 'password.txt'
if (-not (Test-Path $Keytool)) { $Keytool = (Get-Command keytool).Source }

# A second run only uploads the key that already exists; it never replaces it.
if (-not (Test-Path $store)) {
    New-Item -ItemType Directory -Force $folder | Out-Null
    $bytes = [Security.Cryptography.RandomNumberGenerator]::GetBytes(24)
    $env:RADIOLET_KEY_PASSWORD = [Convert]::ToBase64String($bytes)
    & $Keytool -genkeypair -keystore $store -storetype PKCS12 -alias radiolet -keyalg RSA -keysize 4096 `
        -validity 10000 -dname 'CN=Radiolet' -storepass:env RADIOLET_KEY_PASSWORD -keypass:env RADIOLET_KEY_PASSWORD
    Set-Content -Path $secret -Value $env:RADIOLET_KEY_PASSWORD -NoNewline
}

$repo = 'kalkanozgur/radiolet'
[Convert]::ToBase64String([IO.File]::ReadAllBytes($store)) | gh secret set ANDROID_KEYSTORE --repo $repo
Get-Content $secret -Raw | gh secret set ANDROID_KEY_PASSWORD --repo $repo
Remove-Item Env:RADIOLET_KEY_PASSWORD -ErrorAction SilentlyContinue
Write-Host "Tamam. Anahtarı yedekle: $folder"
