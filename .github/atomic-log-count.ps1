# A just-started redirected native process already owns its stderr file but
# may not have written any bytes. PowerShell Get-Content -Raw returns a
# null string in that interval; Regex.Matches rejects it even after [string].
function Get-AtomicLogMarkerCount([string]$Path, [string]$Marker) {
    if ([string]::IsNullOrEmpty($Marker)) { throw 'Empty native log marker' }
    $raw = Get-Content -LiteralPath $Path -Raw -ErrorAction Stop
    if ([string]::IsNullOrEmpty($raw)) { return 0 }
    return [regex]::Matches($raw, [regex]::Escape($Marker)).Count
}
