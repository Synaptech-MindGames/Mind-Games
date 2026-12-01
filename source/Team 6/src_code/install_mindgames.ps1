param(
    [switch]$RefreshPathOnly
)

function Invoke-MindgamesSetup {
    param([bool]$RefreshOnly)

    $ErrorActionPreference = 'Stop'
    $installerExitCode = 0

    if (-not $RefreshOnly) {
        $batchInstaller = Join-Path $PSScriptRoot 'install_mindgames.bat'
        if (-not (Test-Path -LiteralPath $batchInstaller -PathType Leaf)) {
            throw "Windows installer not found: $batchInstaller"
        }

        & $batchInstaller
        $installerExitCode = $LASTEXITCODE
    }

    $pipxOutput = @(& py -3.13 -m pipx environment --value PIPX_BIN_DIR 2>&1)
    $pipxExitCode = $LASTEXITCODE
    if ($pipxExitCode -ne 0) {
        throw "Could not query pipx's application directory: $($pipxOutput -join ' ')"
    }

    $pipxBinDir = ($pipxOutput -join [Environment]::NewLine).Trim()
    if (-not $pipxBinDir) {
        throw 'pipx returned an empty application directory.'
    }

    $normalizedBinDir = $pipxBinDir.TrimEnd([char[]]@('\', '/'))
    $alreadyOnPath = $false
    foreach ($entry in ($env:Path -split ';')) {
        if ([string]::Equals(
                $entry.TrimEnd([char[]]@('\', '/')),
                $normalizedBinDir,
                [StringComparison]::OrdinalIgnoreCase
            )) {
            $alreadyOnPath = $true
            break
        }
    }
    if (-not $alreadyOnPath) {
        $env:Path = "$pipxBinDir;$env:Path"
    }

    $env:MINDGAMES_SOURCE_ROOT = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot 'interface'))
    if (-not (Get-Command mindgames -ErrorAction SilentlyContinue)) {
        throw "PATH was refreshed, but mindgames is not resolvable from $pipxBinDir."
    }

    if ($installerExitCode -ne 0) {
        throw "Installer failed with exit code $installerExitCode. The current PowerShell PATH was refreshed."
    }

    Write-Host 'Current PowerShell PATH refreshed; you can now run mindgames in this terminal.'
}

try {
    Invoke-MindgamesSetup -RefreshOnly:$RefreshPathOnly.IsPresent
}
finally {
    Remove-Item Function:\Invoke-MindgamesSetup -ErrorAction SilentlyContinue
}
