<#
.SYNOPSIS
    One-touch OpenSSH client setup on Windows 10/11 for RustDrive NAS.

.DESCRIPTION
    1. Checks/enables the Windows OpenSSH Client capability.
    2. Generates an ed25519 key pair (~/.ssh/id_ed25519_rustdrive) if missing.
    3. Copies the public key to the Ubuntu server (~/.ssh/authorized_keys) idempotently.
    4. Writes a managed block in ~/.ssh/config for Host nas (LAN), Host nas-ts (Tailscale),
       and a commented Host nas-cf template for v1.x Cloudflare Access SSH.
    5. Adds a "RustDrive NAS" profile to Windows Terminal settings.json if installed.
#>
[CmdletBinding()]
param(
    [string]$ServerUser,
    [string]$LanHost,
    [string]$TailscaleHost,
    [int]$Port = 22,
    [string]$KeyName = "id_ed25519_rustdrive",
    [string]$CfSshHost = "ssh.example.com",
    [switch]$SkipCopyKey,
    [switch]$SkipWindowsTerminal
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

function Write-Utf8NoBom {
    param(
        [Parameter(Mandatory = $true)][string]$Path,
        [Parameter(Mandatory = $true)][string]$Content
    )
    $utf8NoBom = New-Object System.Text.UTF8Encoding($false)
    [System.IO.File]::WriteAllText($Path, $Content, $utf8NoBom)
}

function Test-IsAdministrator {
    $identity = [Security.Principal.WindowsIdentity]::GetCurrent()
    $principal = New-Object Security.Principal.WindowsPrincipal($identity)
    return $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
}

function Ensure-OpenSshClient {
    $sshCmd = Get-Command ssh.exe -ErrorAction SilentlyContinue
    $keygenCmd = Get-Command ssh-keygen.exe -ErrorAction SilentlyContinue
    if ($sshCmd -and $keygenCmd) {
        Write-Host "[OK] OpenSSH Client found: $($sshCmd.Source)" -ForegroundColor Green
        return
    }

    Write-Host "[INFO] OpenSSH Client not found in PATH. Checking Windows Capability..." -ForegroundColor Yellow
    if (-not (Test-IsAdministrator)) {
        throw "OpenSSH Client is not installed. Run PowerShell as Administrator and re-run this script, or run: Add-WindowsCapability -Online -Name OpenSSH.Client~~~~0.0.1.0"
    }

    $cap = Get-WindowsCapability -Online | Where-Object { $_.Name -like "OpenSSH.Client*" } | Select-Object -First 1
    if ($null -eq $cap) {
        throw "Could not find OpenSSH.Client Windows Capability on this system."
    }

    if ($cap.State -ne "Installed") {
        Write-Host "[INFO] Installing $($cap.Name)..." -ForegroundColor Cyan
        Add-WindowsCapability -Online -Name $cap.Name | Out-Null
    }

    # Refresh PATH for current session
    $openSshDir = Join-Path $env:WINDIR "System32\OpenSSH"
    if ((Test-Path $openSshDir) -and ($env:Path -notlike "*$openSshDir*")) {
        $env:Path = "$openSshDir;$env:Path"
    }

    if (-not (Get-Command ssh.exe -ErrorAction SilentlyContinue)) {
        throw "OpenSSH Client installation finished, but ssh.exe is still not in PATH. Open a new terminal and retry."
    }
    Write-Host "[OK] OpenSSH Client installed." -ForegroundColor Green
}

function Update-SshConfigManagedBlock {
    param(
        [Parameter(Mandatory = $true)][string]$ConfigPath,
        [Parameter(Mandatory = $true)][string]$ManagedBlock
    )
    $beginMarker = "# >>> RustDrive NAS managed block >>>"
    $endMarker = "# <<< RustDrive NAS managed block <<<"
    $wrapped = "$beginMarker`n$ManagedBlock`n$endMarker"

    $existing = ""
    if (Test-Path $ConfigPath) {
        $existing = [System.IO.File]::ReadAllText($ConfigPath)
    }

    $pattern = "(?s)# >>> RustDrive NAS managed block >>>.*?# <<< RustDrive NAS managed block <<<"
    if ($existing -match $pattern) {
        $updated = [regex]::Replace($existing, $pattern, [System.Text.RegularExpressions.MatchEvaluator]{ param($m) $wrapped })
    } elseif ([string]::IsNullOrWhiteSpace($existing)) {
        $updated = $wrapped + "`n"
    } else {
        $updated = $existing.TrimEnd("`r", "`n") + "`n`n" + $wrapped + "`n"
    }

    Write-Utf8NoBom -Path $ConfigPath -Content ($updated -replace "`r`n", "`n")
}

function Add-WindowsTerminalProfile {
    param(
        [Parameter(Mandatory = $true)][string]$ProfileGuid,
        [Parameter(Mandatory = $true)][string]$ProfileName
    )

    $candidatePaths = @(
        (Join-Path $env:LOCALAPPDATA "Packages\Microsoft.WindowsTerminal_8wekyb3d8bbwe\LocalState\settings.json"),
        (Join-Path $env:LOCALAPPDATA "Packages\Microsoft.WindowsTerminalPreview_8wekyb3d8bbwe\LocalState\settings.json"),
        (Join-Path $env:LOCALAPPDATA "Microsoft\Windows Terminal\settings.json")
    )

    $updatedCount = 0
    foreach ($settingsPath in $candidatePaths) {
        if (-not (Test-Path $settingsPath)) {
            continue
        }

        $raw = [System.IO.File]::ReadAllText($settingsPath)
        # Strip full-line // comments if present before ConvertFrom-Json (PS 5.1 compatibility)
        $cleanJson = ($raw -split "`r?`n" | Where-Object { $_ -notmatch '^\s*//' }) -join "`n"
        try {
            $json = $cleanJson | ConvertFrom-Json
        } catch {
            Write-Warning "Could not parse Windows Terminal settings at $settingsPath ($($_.Exception.Message)). Skipping."
            continue
        }

        if ($null -eq $json.profiles -or $null -eq $json.profiles.list) {
            Write-Warning "Unexpected Windows Terminal schema in $settingsPath. Skipping."
            continue
        }

        $backupPath = "$settingsPath.bak.$(Get-Date -Format 'yyyyMMddHHmmss')"
        Copy-Item -Path $settingsPath -Destination $backupPath -Force

        $newProfile = [PSCustomObject]@{
            guid              = $ProfileGuid
            name              = $ProfileName
            commandline       = "ssh.exe nas"
            startingDirectory = "%USERPROFILE%"
            tabTitle          = $ProfileName
            cursorShape       = "bar"
        }

        $profilesList = [System.Collections.ArrayList]@($json.profiles.list)
        $existingIdx = -1
        for ($i = 0; $i -lt $profilesList.Count; $i++) {
            $p = $profilesList[$i]
            if ($p.guid -eq $ProfileGuid -or $p.name -eq $ProfileName) {
                $existingIdx = $i
                break
            }
        }

        if ($existingIdx -ge 0) {
            $profilesList[$existingIdx] = $newProfile
            Write-Host "[OK] Updated '$ProfileName' profile in $settingsPath" -ForegroundColor Green
        } else {
            [void]$profilesList.Add($newProfile)
            Write-Host "[OK] Added '$ProfileName' profile to $settingsPath" -ForegroundColor Green
        }

        $json.profiles.list = @($profilesList)
        $serialized = $json | ConvertTo-Json -Depth 32
        Write-Utf8NoBom -Path $settingsPath -Content $serialized
        $updatedCount++
    }

    if ($updatedCount -eq 0) {
        Write-Host "[INFO] Windows Terminal settings.json not found. You can import tools/windows/wt-profile.json manually later." -ForegroundColor Yellow
    }
}

# --- Main flow ---
Write-Host "=== RustDrive Windows SSH Setup ===" -ForegroundColor Cyan
Ensure-OpenSshClient

if ([string]::IsNullOrWhiteSpace($ServerUser)) {
    $ServerUser = Read-Host "Enter Ubuntu Server SSH username (e.g. ubuntu)"
}
if ([string]::IsNullOrWhiteSpace($ServerUser)) {
    throw "ServerUser is required."
}

if ([string]::IsNullOrWhiteSpace($LanHost)) {
    $LanHost = Read-Host "Enter NAS LAN IP or hostname (e.g. 192.168.1.50)"
}
if ([string]::IsNullOrWhiteSpace($LanHost)) {
    throw "LanHost is required."
}

if ([string]::IsNullOrWhiteSpace($TailscaleHost)) {
    $TailscaleHost = Read-Host "Enter NAS Tailscale hostname/IP (optional, e.g. nas.tailnet.ts.net; press Enter to set placeholder)"
    if ([string]::IsNullOrWhiteSpace($TailscaleHost)) {
        $TailscaleHost = "nas.your-tailnet.ts.net"
    }
}

$sshDir = Join-Path $env:USERPROFILE ".ssh"
if (-not (Test-Path $sshDir)) {
    New-Item -ItemType Directory -Path $sshDir -Force | Out-Null
}

$privKeyPath = Join-Path $sshDir $KeyName
$pubKeyPath = "$privKeyPath.pub"

if (-not (Test-Path $privKeyPath)) {
    Write-Host "[INFO] Generating ed25519 key pair at $privKeyPath..." -ForegroundColor Cyan
    $comment = "rustdrive-$($env:USERNAME)@$($env:COMPUTERNAME)"
    & ssh-keygen.exe -t ed25519 -a 64 -f $privKeyPath -C $comment
    if ($LASTEXITCODE -ne 0) {
        throw "ssh-keygen failed with exit code $LASTEXITCODE"
    }
} else {
    Write-Host "[OK] Using existing ed25519 key: $privKeyPath" -ForegroundColor Green
}

if (-not (Test-Path $pubKeyPath)) {
    throw "Public key not found at $pubKeyPath"
}

$pubKeyContent = ([System.IO.File]::ReadAllText($pubKeyPath)).Trim()

if (-not $SkipCopyKey) {
    Write-Host "[INFO] Copying public key to ${ServerUser}@${LanHost}:${Port}..." -ForegroundColor Cyan
    Write-Host "       (Enter your Ubuntu password if prompted; subsequent logins will use the ed25519 key)" -ForegroundColor Gray

    $remoteCmd = "mkdir -p ~/.ssh && chmod 700 ~/.ssh && touch ~/.ssh/authorized_keys && chmod 600 ~/.ssh/authorized_keys && grep -qxF '$pubKeyContent' ~/.ssh/authorized_keys || printf '%s\n' '$pubKeyContent' >> ~/.ssh/authorized_keys"
    & ssh.exe -p $Port -o PubkeyAuthentication=yes -o StrictHostKeyChecking=accept-new "${ServerUser}@${LanHost}" $remoteCmd
    if ($LASTEXITCODE -ne 0) {
        Write-Warning "Failed to copy public key automatically. Ensure SSH is reachable on ${LanHost}:${Port} or add the key manually:"
        Write-Host "  $pubKeyContent" -ForegroundColor Yellow
    } else {
        Write-Host "[OK] Public key installed on ${ServerUser}@${LanHost}." -ForegroundColor Green
    }
}

$identityTilde = "~/.ssh/$KeyName"
$sshConfigPath = Join-Path $sshDir "config"
$managedBlock = @"
Host nas
    HostName $LanHost
    Port $Port
    User $ServerUser
    IdentityFile $identityTilde
    IdentitiesOnly yes
    ServerAliveInterval 60
    ServerAliveCountMax 3

Host nas-ts
    HostName $TailscaleHost
    Port $Port
    User $ServerUser
    IdentityFile $identityTilde
    IdentitiesOnly yes
    ServerAliveInterval 60
    ServerAliveCountMax 3

# v1.x Cloudflare Access SSH template (uncomment after configuring Named Tunnel + Access)
# Host nas-cf
#     HostName $CfSshHost
#     User $ServerUser
#     IdentityFile $identityTilde
#     IdentitiesOnly yes
#     ProxyCommand cloudflared.exe access ssh --hostname %h
"@

Update-SshConfigManagedBlock -ConfigPath $sshConfigPath -ManagedBlock $managedBlock
Write-Host "[OK] Updated $sshConfigPath (Hosts: nas, nas-ts, commented nas-cf)." -ForegroundColor Green

if (-not $SkipWindowsTerminal) {
    Add-WindowsTerminalProfile -ProfileGuid "{7c4b8e21-8b4d-4d6e-9f12-727573746472}" -ProfileName "RustDrive NAS"
}

Write-Host ""
Write-Host "=== Setup Complete ===" -ForegroundColor Green
Write-Host "Test LAN SSH:       ssh nas"
Write-Host "Test Tailscale SSH: ssh nas-ts"
Write-Host "Public key:         $pubKeyPath"
