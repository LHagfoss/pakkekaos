# Usage: irm https://pakkekaos.lhagfoss.com/install.ps1 | iex
# `pakkekaos --update` runs this too, with PAKKEKAOS_HAVE set to its version.
# Only ASCII here: Windows PowerShell 5 guesses the encoding.

function Install-Pakkekaos {
    $ErrorActionPreference = 'Stop'
    $ProgressPreference = 'SilentlyContinue'
    # Windows PowerShell 5 may not offer TLS 1.2 by itself.
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor 3072

    $releases = 'https://github.com/LHagfoss/pakkekaos/releases'
    $animate = $env:PAKKEKAOS_INSTALL_ANIMATE -or -not [Console]::IsOutputRedirected
    $bar = @{ Shown = 0; Tick = 0 }
    $block = [string][char]0x2588

    # Moves the bar smoothly to this many percent.
    function Move-Bar([int]$to, [string]$text) {
        while ($animate -and $bar.Shown -lt $to) {
            $bar.Shown = [Math]::Min($to, $bar.Shown + 3)
            $bar.Tick++
            Write-Host "`r  " -NoNewline
            for ($i = 0; $i -lt 30; $i++) {
                # Striped like a candy cane that turns.
                if ($i * 100 -ge $bar.Shown * 30) { Write-Host '-' -NoNewline -ForegroundColor DarkGray }
                elseif (($i + $bar.Tick) % 4 -lt 2) { Write-Host $block -NoNewline -ForegroundColor Red }
                else { Write-Host $block -NoNewline -ForegroundColor White }
            }
            Write-Host (' {0,3}%  {1,-14}' -f $bar.Shown, $text) -NoNewline -ForegroundColor Yellow
            Start-Sleep -Milliseconds 25
        }
    }

    function Save-File([string]$from, [string]$to) {
        $reply = [Net.WebRequest]::Create($from).GetResponse()
        $in = $reply.GetResponseStream()
        $out = [IO.File]::Create($to)
        try {
            $buffer = New-Object byte[] 65536
            $got = 0
            while (($n = $in.Read($buffer, 0, $buffer.Length)) -gt 0) {
                $out.Write($buffer, 0, $n)
                $got += $n
                if ($reply.ContentLength -gt 0) { Move-Bar (90 * $got / $reply.ContentLength) 'Downloading...' }
            }
        } finally {
            $out.Close()
            $reply.Close()
        }
    }

    if ($animate) {
        Write-Host ''
        foreach ($row in @(
            '#^# #^# # # # # #^^ # # #^# #^# #^^',
            '#^^ #^# #^_ #^_ #^  #^_ #^# # # ^^#',
            '^   ^ ^ ^ ^ ^ ^ ^^^ ^ ^ ^ ^ ^^^ ^^^')) {
            $row = $row.Replace('#', $block).Replace('^', [string][char]0x2580).Replace('_', [string][char]0x2584)
            Write-Host "    $row" -ForegroundColor Red
        }
        Write-Host ''
    } else {
        Write-Host 'Downloading Pakkekaos...'
    }
    if ($env:PAKKEKAOS_HAVE -and -not $env:PAKKEKAOS_INSTALL_ARTIFACTS) {
        # The newest release is wherever this page sends us.
        $ask = [Net.WebRequest]::Create("$releases/latest")
        $ask.Method = 'HEAD'
        $reply = $ask.GetResponse()
        $newest = $reply.ResponseUri.Segments[-1]
        $reply.Close()
        if ($newest -eq "v$env:PAKKEKAOS_HAVE") {
            Write-Host "  You already have the newest version, $env:PAKKEKAOS_HAVE." -ForegroundColor Green
            return
        }
    }
    $asset = 'pakkekaos-windows-x86_64.zip'
    $bin = $env:PAKKEKAOS_BIN_DIR
    if (-not $bin) { $bin = Join-Path $env:LOCALAPPDATA 'Programs\Pakkekaos' }
    $tmp = Join-Path ([IO.Path]::GetTempPath()) ('pakkekaos-' + [Guid]::NewGuid())
    New-Item -ItemType Directory -Path $tmp | Out-Null
    try {
        $zip = Join-Path $tmp $asset
        $sums = Join-Path $tmp 'SHA256SUMS'
        if ($env:PAKKEKAOS_INSTALL_ARTIFACTS) {
            $from = ([Uri](Resolve-Path $env:PAKKEKAOS_INSTALL_ARTIFACTS).Path).AbsoluteUri
        } else {
            $from = "$releases/latest/download"
        }
        Save-File "$from/$asset" $zip
        Save-File "$from/SHA256SUMS" $sums
        $line = @(Get-Content $sums | Where-Object { $_ -match ('\s\*?' + [Regex]::Escape($asset) + '$') })
        if ($line.Count -ne 1) { throw "No checksum for $asset." }
        $hash = (Get-FileHash -Algorithm SHA256 $zip).Hash
        if (($line[0] -split '\s')[0] -ne $hash) { throw 'The download is damaged. Try again.' }
        Expand-Archive $zip -DestinationPath $tmp

        # Before touching the version already installed.
        $version = ([string](& (Join-Path $tmp 'pakkekaos.exe') --version)) -replace '^\S+ '
        if ($LASTEXITCODE -ne 0) { throw 'Pakkekaos does not run on this computer.' }

        New-Item -ItemType Directory -Force -Path $bin | Out-Null
        $exe = Join-Path $bin 'pakkekaos.exe'
        $old = "$exe.old"
        # A running game can be renamed but not replaced.
        if (Test-Path $old) { Remove-Item -Force $old -ErrorAction SilentlyContinue }
        if (Test-Path $old) { $old = "$exe.$([Guid]::NewGuid()).old" }
        if (Test-Path $exe) { Move-Item -Force $exe $old }
        Move-Item (Join-Path $tmp 'pakkekaos.exe') $exe
        Move-Bar 100 'Unwrapping...'
    } finally {
        Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue
    }

    if (-not $env:PAKKEKAOS_BIN_DIR) {
        $path = [string][Environment]::GetEnvironmentVariable('Path', 'User')
        if (($path -split ';') -notcontains $bin) {
            [Environment]::SetEnvironmentVariable('Path', ($path.TrimEnd(';') + ";$bin").TrimStart(';'), 'User')
        }
        if (($env:Path -split ';') -notcontains $bin) { $env:Path += ";$bin" }
    }
    Write-Host ''
    if ($env:PAKKEKAOS_HAVE) {
        Write-Host "  Updated $env:PAKKEKAOS_HAVE to $version." -ForegroundColor Green
        return
    }
    Write-Host "  Installed $version." -ForegroundColor Green
    Write-Host ''
    Write-Host '  Start the game with:'
    Write-Host ''
    Write-Host '      pakkekaos' -ForegroundColor Yellow
    Write-Host ''
}

# Run only once the whole script has been downloaded.
Install-Pakkekaos
