# Fixed, read-only catalog query. No shell execution of inventory values.
$ErrorActionPreference = 'SilentlyContinue'
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
Add-Type -AssemblyName System.Drawing
$apps = @{}
function Read-LocalIcon([string]$value) {
    if (!$value) {return}
    $file = [Environment]::ExpandEnvironmentVariables(($value -replace ',\s*-?\d+$','').Trim('"'))
    if ($file -notmatch '^[A-Za-z]:\\.*\.(exe|ico)$') {return}
    try {
        if ([IO.DriveInfo]::new($file.Substring(0,1)).DriveType -ne 'Fixed' -or ![IO.File]::Exists($file)) {return}
        $ico = [Drawing.Icon]::ExtractAssociatedIcon($file)
        if (!$ico) {return}
        $image = $ico.ToBitmap()
        $stream = [IO.MemoryStream]::new()
        $image.Save($stream,[Drawing.Imaging.ImageFormat]::Png)
        return [Convert]::ToBase64String($stream.ToArray())
    } catch {} finally {
        if ($stream) {$stream.Dispose()}
        if ($image) {$image.Dispose()}
        if ($ico) {$ico.Dispose()}
    }
}
$regLocations = @(
    @{root='HKCU'; base='Software\Microsoft\Windows\CurrentVersion\Uninstall'},
    @{root='HKLM'; base='Software\Microsoft\Windows\CurrentVersion\Uninstall'},
    @{root='HKLM'; base='Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall'},
    @{root='HKCU'; base='Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall'}
)
foreach ($loc in $regLocations) {
    $regPath = "$($loc.root):\$($loc.base)\*"
    foreach ($app in Get-ItemProperty -Path $regPath) {
        $name = ([string]$app.DisplayName).Trim()
        if (!$name -or $app.SystemComponent -eq 1 -or $apps.ContainsKey($name)) {continue}
        $unins = ([string]$app.UninstallString).Trim()
        $quiet = ([string]$app.QuietUninstallString).Trim()
        $noRemove = ($app.NoRemove -eq 1)
        $apps[$name] = @{
            name=$name
            source='Desktop'
            bytes=([long]$app.EstimatedSize * 1024)
            removable=(!$noRemove -and [bool]($unins -or $quiet))
            publisher=([string]$app.Publisher).Trim()
            version=([string]$app.DisplayVersion).Trim()
            icon=[string](Read-LocalIcon $app.DisplayIcon)
            install_location=([string]$app.InstallLocation).Trim().Trim('"')
            reg_root=$loc.root
            reg_key="$($loc.base)\$($app.PSChildName)"
            package_full=''
            shortcut_path=''
        }
    }
}
$shortcuts = @{}
$shell = New-Object -ComObject WScript.Shell
foreach ($location in 'StartMenu','CommonStartMenu') {
    $folder = [Environment]::GetFolderPath($location)
    if (!$folder) {continue}
    foreach ($link in Get-ChildItem -LiteralPath $folder -Recurse -File -Filter '*.lnk') {
        $shortcuts[$link.BaseName]=$link.FullName
    }
}
$packageIcons = @{}
$packages = @{}
foreach ($package in Get-AppxPackage) {
    if (!$package.InstallLocation -or $package.IsFramework) {continue}
    $assetFolder = Join-Path $package.InstallLocation 'Assets'
    $asset = Get-ChildItem -LiteralPath $assetFolder -Filter '*44*png' -File | Where-Object Length -LT 24000 | Select-Object -First 1
    if ($asset) {$packageIcons[$package.PackageFamilyName]=$asset.FullName}
    $packages[$package.PackageFamilyName] = @{
        full=[string]$package.PackageFullName
        install=[string]$package.InstallLocation
        version=[string]$package.Version
        removable=(!$package.NonRemovable -and $package.SignatureKind -ne 'System')
    }
}
foreach ($entry in Get-StartApps) {
    $name = ([string]$entry.Name).Trim()
    if (!$name) {continue}
    $icon=''
    $target=''
    if ($shortcuts[$name] -and $shell) {
        $target = $shell.CreateShortcut($shortcuts[$name]).TargetPath
        if (!$apps.ContainsKey($name) -and $target -like "$env:SystemDrive\*.exe" -and ![IO.File]::Exists($target)) {continue}
        $icon=[string](Read-LocalIcon $target)
    }
    if ($apps.ContainsKey($name)) {
        if (!$apps[$name].icon) {$apps[$name].icon=[string]$icon}
        if (!$apps[$name].shortcut_path -and $shortcuts[$name]) {$apps[$name].shortcut_path=[string]$shortcuts[$name]}
        if (!$apps[$name].install_location -and $target -and [IO.File]::Exists($target)) {
            $apps[$name].install_location = Split-Path -Parent $target
        }
        continue
    }
    $family = ([string]$entry.AppID).Split('!')[0]
    $asset = $packageIcons[$family]
    if ($asset) {$icon=[Convert]::ToBase64String([IO.File]::ReadAllBytes($asset))}
    $pkg = $packages[$family]
    $source = if ($entry.AppID -like '*!*') {'Paket Windows'} else {'Menu Start'}
    $installLoc = if ($pkg) {$pkg.install} elseif ($target -and [IO.File]::Exists($target)) {Split-Path -Parent $target} else {''}
    $apps[$name] = @{
        name=$name
        source=$source
        publisher=''
        version=if ($pkg) {$pkg.version} else {''}
        bytes=0
        removable=if ($pkg) {[bool]$pkg.removable} else {$false}
        icon=$icon
        install_location=$installLoc
        reg_root=''
        reg_key=''
        package_full=if ($pkg) {$pkg.full} else {''}
        shortcut_path=if ($shortcuts[$name]) {[string]$shortcuts[$name]} else {''}
    }
}
ConvertTo-Json -InputObject @($apps.Values | Sort-Object name) -Compress
