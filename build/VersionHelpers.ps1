function Get-RepoVersion {
    param([string]$RepoRoot)
    $versionPath = Join-Path $RepoRoot "version.json"
    $json = Get-Content -LiteralPath $versionPath -Raw | ConvertFrom-Json
    $version = [string]$json.version
    if ([string]::IsNullOrWhiteSpace($version)) {
        throw "Version in version.json nicht gefunden."
    }
    return $version.Trim()
}

function Get-UpdateChannelFromVersion {
    param([string]$Version)
    if ($Version -match '(?i)alpha') { return "Alpha" }
    if ($Version -match '(?i)beta') { return "Beta" }
    return "Stable"
}
