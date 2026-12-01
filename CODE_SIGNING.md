# Windows Code Signing Guide

This document explains how Windows Authenticode code signing works for **Rust RAM Disk** (`rust_ram_disk`) across public releases and local development builds.

---

## 1. Public Releases vs. Local Self-Signed Builds

Windows evaluates downloaded executables and `.msi` installers through two distinct mechanisms:

1. **Authenticode & UAC Verification (Local Certificate Store):** Verifies that the binary has not been tampered with since signing and displays the publisher identity in Windows Properties and UAC elevation prompts.
2. **Microsoft Defender SmartScreen (Cloud Reputation):** When a file is downloaded through a web browser, Windows attaches a Mark of the Web (`Zone.Identifier`) stream and checks the file hash and certificate reputation against Microsoft's cloud service.

| Signing Method | Authenticode / UAC Verified Publisher | Eliminates SmartScreen for Public Browser Downloads | Intended Use |
| :--- | :--- | :--- | :--- |
| **Public CA / SignPath Foundation** | Yes (globally trusted) | Yes (builds cloud reputation under a publicly trusted CA) | Official public GitHub Releases |
| **Local Self-Signed Certificate** | Yes (on machines where the `.cer` is imported) | **No** (SmartScreen ignores locally imported self-signed root CAs) | Local development, CI dry runs, and private testing |

> **Note on Local Testing:** On a development or test machine, binaries built locally or downloaded via CLI (`gh release download`) do not receive a browser `Zone.Identifier` tag. If you download an artifact via a browser for local testing, you can clear the Mark of the Web with `Unblock-File -Path .\RustRAMDisk-v*-x64.msi`.

---

## 2. Official Release Signing Policy

- Official Windows release builds are produced transparently on GitHub-hosted Actions runners from tagged commits in this public repository ([`.github/workflows/release.yml`](.github/workflows/release.yml)).
- Release artifacts are accompanied by `SHA256SUMS.txt` checksums for integrity verification.
- For SignPath-signed releases, free code signing is provided by [SignPath.io](https://signpath.io/), certificate by [SignPath Foundation](https://signpath.org/).

---

## 3. Local Development Code Signing (`manage-code-signing.ps1`)

For local development and Authenticode/UAC testing, the repository includes [`scripts/manage-code-signing.ps1`](scripts/manage-code-signing.ps1) (backed by `common/scripts/manage-code-signing.ps1`), which discovers `signtool.exe` from the Windows 10/11 SDK and stores development certificates under `$HOME\.code-signing`.

### Prerequisites
- Windows 10 (1809+) or Windows 11
- Windows SDK (`signtool.exe`)
- PowerShell 7+ (`pwsh`)

### Common Commands

```powershell
# 1. Inspect SDK and local certificate trust status
./scripts/manage-code-signing.ps1 -Action Status

# 2. Create a local development self-signed Code Signing certificate (.pfx & .cer)
./scripts/manage-code-signing.ps1 -Action Create

# 3. Trust the public key locally (run elevated as Administrator to also populate LocalMachine for UAC)
./scripts/manage-code-signing.ps1 -Action InstallTrust

# 4. Sign a local MSI or EXE with an RFC 3161 timestamp
./scripts/manage-code-signing.ps1 -Action Sign -Path .\release-artifacts
```

---

## 4. Verifying an Authenticode Signature

### PowerShell
```powershell
Get-AuthenticodeSignature .\release-artifacts\RustRAMDisk-v*-x64.msi
```

A valid signature returns `Status: Valid` along with the `SignerCertificate` subject and RFC 3161 timestamp certificate.

### Windows Explorer
1. Right-click the `.msi` or `.exe` file and select **Properties**.
2. Open the **Digital Signatures** tab.
3. Select the signature entry and click **Details** to verify that Windows reports *"This digital signature is OK."*
