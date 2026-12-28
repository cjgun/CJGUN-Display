[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Folder,
    [Parameter(Mandatory)][string]$Version,
    [Parameter(Mandatory)][ValidateSet('Unsigned', 'Signed')][string]$Mode
)

$ErrorActionPreference = 'Stop'
$files = @(Get-ChildItem -LiteralPath $Folder -Force)
$expected = @('CJGUN-Display.exe', 'CJGUN-Video.exe')
if ($files.Count -ne 2 -or (Compare-Object -ReferenceObject $expected -DifferenceObject $files.Name -CaseSensitive)) {
    throw 'Expected exactly CJGUN-Display.exe and CJGUN-Video.exe'
}

foreach ($file in $files) {
    if ($file.PSIsContainer -or ($file.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        throw "Unexpected directory or link: $($file.Name)"
    }
    $info = $file.VersionInfo
    if ($info.ProductName -cne 'CJGUN Display' -or $info.CompanyName -cne 'CJGUN' -or
        $info.ProductVersion -cne $Version -or $info.FileVersion -cne $Version) {
        throw "Unexpected product, company or version in $($file.Name)"
    }
    $signature = Get-AuthenticodeSignature -LiteralPath $file.FullName
    if ($Mode -eq 'Signed') {
        if ($signature.Status -ne 'Valid' -or $signature.SignatureType -ne 'Authenticode' -or
            -not $signature.TimeStamperCertificate) {
            throw "Expected a valid timestamped Authenticode signature on $($file.Name)"
        }
        $publisher = $signature.SignerCertificate.GetNameInfo(
            [System.Security.Cryptography.X509Certificates.X509NameType]::SimpleName, $false)
        if ($publisher -cne 'SignPath Foundation') {
            throw "Unexpected publisher on $($file.Name)"
        }
    } elseif ($signature.Status -ne 'NotSigned') {
        throw "Expected an unsigned input: $($file.Name)"
    }
    $digest = (Get-FileHash -LiteralPath $file.FullName -Algorithm SHA256).Hash
    Write-Output "$($file.Name) $Version $($signature.Status) SHA256 $digest"
}
