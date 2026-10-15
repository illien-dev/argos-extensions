# Builds the language plugins of extensions\ for wasm32-wasip2 and packs each into an
# archive the service installs, with a local index:
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File extensions\tool\package.ps1
#
# Writes target\extensions\dist\<id>-<version>.tar.gz and
# target\extensions\dist\index.json, whose archive_url are file: URLs and whose sha256
# are the archives'. Point the service at it with
#   argos settings set extensions.index_url <the file: URL this script prints>
# With -BaseUrl <url ending in '/'> the archive_url are that URL plus each archive's name
# instead: what the public index's release workflow publishes.
#
# An archive holds extension.toml; extension.wasm when the plugin is a crate (it has a
# Cargo.toml: language servers); grammars\<name>.wasm for each [grammars.<name>]; and
# the plugin's languages\ folder (languages\<Name>\highlights.scm and the rest).
#
# Grammars. A [grammars.<name>] with `repository` and `rev` (and `path`, the grammar's
# folder in the repository) is fetched with git into target\extensions\grammars\ and
# its src\parser.c (and src\scanner.c) compiled to a WebAssembly module the way
# `tree-sitter build --wasm` makes one, which Tree-sitter's wasm loader loads:
#   clang --target=wasm32-wasip1 -fPIC -shared -Os -nostdlib -fno-exceptions
#         -fvisibility=hidden -Wl,--export=tree_sitter_<name> -Wl,--allow-undefined
#         -Wl,--no-entry
# The C library a grammar may call is the one the loader gives it (tree-sitter's
# lib/src/wasm-stdlib/imports.txt); extensions\tool\wasm-libc\ declares exactly that,
# so no WASI SDK is needed: any clang with the WebAssembly target and wasm-ld will do (the
# LLVM release for Windows has both). The clang of a WASI SDK is used when
# $env:WASI_SDK_PATH names one, else clang on the PATH. The repository must hold the
# generated src\parser.c, as grammar repositories do. A grammar without `repository` is
# taken prebuilt from the plugin's grammars\<name>.wasm.
#
# Needs the wasm32-wasip2 target (rustup target add wasm32-wasip2), and git and clang
# for grammars. Everything it builds stays in target\.

param(
    # Where the archives will be downloaded from (a release's download folder, ending
    # in '/'); empty for file: URLs to target\extensions\dist.
    [string]$BaseUrl = ''
)

$ErrorActionPreference = 'Stop'
$extensions = Split-Path -Parent $PSScriptRoot
$repo = Split-Path -Parent $extensions
$target = Join-Path $repo 'target\extensions'
$dist = Join-Path $target 'dist'
$stageRoot = Join-Path $target 'stage'
$grammarRoot = Join-Path $target 'grammars'
$wasmLibc = Join-Path $PSScriptRoot 'wasm-libc'

$installed = & rustup target list --installed
if (-not ($installed -contains 'wasm32-wasip2')) {
    Write-Host 'the wasm32-wasip2 target is not installed: rustup target add wasm32-wasip2'
    exit 1
}

Write-Host '== cargo build --release --target wasm32-wasip2'
& cargo build --release --target wasm32-wasip2 `
    --manifest-path (Join-Path $extensions 'Cargo.toml') `
    --target-dir (Join-Path $target 'cargo')
if ($LASTEXITCODE -ne 0) {
    Write-Host 'FAILED: the plugins did not build'
    exit 1
}
$wasmDir = Join-Path $target 'cargo\wasm32-wasip2\release'

# The plugins of the index: `[id]` tables with `path` and `version`.
function Read-Index([string]$file) {
    $entries = @()
    $current = $null
    foreach ($line in Get-Content $file) {
        $text = $line.Trim()
        if ($text -match '^\[([a-z0-9-]+)\]$') {
            if ($current) { $entries += $current }
            $current = @{ id = $Matches[1]; path = $Matches[1]; version = '' }
        } elseif ($current -and $text -match '^(path|version)\s*=\s*"([^"]*)"') {
            $current[$Matches[1]] = $Matches[2]
        }
    }
    if ($current) { $entries += $current }
    return $entries
}

# A string value of a TOML file: at its top (before its first table) when
# $section is empty, else in the table [$section].
function Read-TopString([string[]]$lines, [string]$key, [string]$section = '') {
    $current = ''
    foreach ($line in $lines) {
        $text = $line.Trim()
        if ($text -match '^\[([^\]]+)\]$') {
            $current = $Matches[1]
            continue
        }
        if ($current -ne $section) { continue }
        if ($line -match ('^\s*' + [regex]::Escape($key) + '\s*=\s*"((?:[^"\\]|\\.)*)"')) {
            return $Matches[1]
        }
    }
    return ''
}

# Every language named in a `languages = [...]` array or by a [languages.<Name>] table.
function Read-Languages([string[]]$lines) {
    $names = New-Object System.Collections.ArrayList
    foreach ($line in $lines) {
        $found = @()
        if ($line -match '^\s*languages\s*=\s*\[(.*)\]') {
            $found = [regex]::Matches($Matches[1], '"([^"]+)"') | ForEach-Object { $_.Groups[1].Value }
        } elseif ($line.Trim() -match '^\[languages\.([^\].]+)\]$') {
            $found = @($Matches[1].Trim('"'))
        }
        foreach ($name in $found) {
            if (-not $names.Contains($name)) { [void]$names.Add($name) }
        }
    }
    return ,$names.ToArray()
}

# The names of the [grammars.<name>] tables.
function Read-Grammars([string[]]$lines) {
    $names = @()
    foreach ($line in $lines) {
        if ($line.Trim() -match '^\[grammars\.([A-Za-z0-9_-]+)\]$') { $names += $Matches[1] }
    }
    return $names
}

# The clang that compiles grammars.
function Find-Clang {
    if ($env:WASI_SDK_PATH) {
        $sdk = Join-Path $env:WASI_SDK_PATH 'bin\clang.exe'
        if (Test-Path $sdk) { return $sdk }
    }
    $onPath = Get-Command clang -ErrorAction SilentlyContinue
    if ($onPath) { return $onPath.Source }
    return $null
}

# The grammar's source at `rev`, fetched once into target\extensions\grammars\.
function Get-GrammarSource([string]$name, [string]$repository, [string]$rev) {
    $dir = Join-Path $grammarRoot "$name-$rev"
    if (Test-Path (Join-Path $dir '.argos-fetched')) { return $dir }
    if (Test-Path $dir) { Remove-Item -Recurse -Force $dir }
    New-Item -ItemType Directory -Force $dir | Out-Null
    & git -C $dir init -q
    & git -C $dir fetch -q --depth 1 $repository $rev
    if ($LASTEXITCODE -ne 0) { throw "git could not fetch $repository at $rev" }
    & git -C $dir -c advice.detachedHead=false checkout -q FETCH_HEAD
    if ($LASTEXITCODE -ne 0) { throw "git could not check out $rev of $repository" }
    Set-Content -Path (Join-Path $dir '.argos-fetched') -Value $rev -Encoding ascii
    return $dir
}

# Compiles the grammar in $source (its src\ folder) to $out.
function Build-Grammar([string]$name, [string]$source, [string]$out) {
    $src = Join-Path $source 'src'
    if (-not (Test-Path (Join-Path $src 'parser.c'))) {
        throw "$src holds no parser.c (the repository must carry the generated parser)"
    }
    if (Test-Path (Join-Path $src 'scanner.cc')) {
        throw "the grammar $name has a C++ scanner, which is not supported"
    }
    $clang = Find-Clang
    if (-not $clang) {
        throw 'no clang: install LLVM (it has the WebAssembly target and wasm-ld), or set WASI_SDK_PATH'
    }
    $files = @('parser.c')
    if (Test-Path (Join-Path $src 'scanner.c')) { $files += 'scanner.c' }
    $symbol = 'tree_sitter_' + ($name -replace '-', '_')
    Push-Location $src
    try {
        & $clang --target=wasm32-wasip1 -o $out -fPIC -shared -Os `
            "-Wl,--export=$symbol" '-Wl,--allow-undefined' '-Wl,--no-entry' `
            -nostdlib -nostdlibinc -isystem $wasmLibc `
            -fno-exceptions -fvisibility=hidden -I . @files
        if ($LASTEXITCODE -ne 0) { throw "clang could not compile the grammar $name" }
    } finally {
        Pop-Location
    }
}

New-Item -ItemType Directory -Force $dist | Out-Null
$tar = Join-Path $env:SystemRoot 'System32\tar.exe'
$index = @()
foreach ($entry in Read-Index (Join-Path $extensions 'extensions.toml')) {
    $id = $entry.id
    $dir = Join-Path $extensions $entry.path
    $manifestFile = Join-Path $dir 'extension.toml'
    $manifest = Get-Content $manifestFile
    $version = Read-TopString $manifest 'version'
    if ((Read-TopString $manifest 'id') -ne $id) {
        Write-Host "FAILED: $manifestFile does not say id = `"$id`""
        exit 1
    }
    if ($entry.version -and $entry.version -ne $version) {
        Write-Host "FAILED: extensions.toml says $id $($entry.version), its extension.toml $version"
        exit 1
    }
    $stage = Join-Path $stageRoot $id
    if (Test-Path $stage) { Remove-Item -Recurse -Force $stage }
    New-Item -ItemType Directory -Force $stage | Out-Null
    Copy-Item $manifestFile (Join-Path $stage 'extension.toml')
    $members = @('extension.toml')

    # A plugin that is a crate has code to run: its language servers.
    $cargoToml = Join-Path $dir 'Cargo.toml'
    if (Test-Path $cargoToml) {
        $crate = Read-TopString (Get-Content $cargoToml) 'name' 'package'
        $wasm = Join-Path $wasmDir (($crate -replace '-', '_') + '.wasm')
        if (-not (Test-Path $wasm)) {
            Write-Host "FAILED: $wasm was not built"
            exit 1
        }
        Copy-Item $wasm (Join-Path $stage 'extension.wasm')
        $members += 'extension.wasm'
    }

    $grammarNames = Read-Grammars $manifest
    if ($grammarNames.Count -gt 0) {
        $into = Join-Path $stage 'grammars'
        New-Item -ItemType Directory -Force $into | Out-Null
        foreach ($grammar in $grammarNames) {
            $section = "grammars.$grammar"
            $repository = Read-TopString $manifest 'repository' $section
            $rev = Read-TopString $manifest 'rev' $section
            if (-not $rev) { $rev = Read-TopString $manifest 'commit' $section }
            $out = Join-Path $into "$grammar.wasm"
            try {
                if ($repository) {
                    if (-not $rev) { throw "[grammars.$grammar] names no rev" }
                    $source = Get-GrammarSource $grammar $repository $rev
                    $sub = Read-TopString $manifest 'path' $section
                    if ($sub) { $source = Join-Path $source $sub }
                    Write-Host "== grammar $grammar ($repository at $rev)"
                    Build-Grammar $grammar $source $out
                } else {
                    $prebuilt = Join-Path $dir "grammars\$grammar.wasm"
                    if (-not (Test-Path $prebuilt)) { throw "[grammars.$grammar] has no repository and $prebuilt is missing" }
                    Copy-Item $prebuilt $out
                }
            } catch {
                Write-Host "FAILED: the grammar $grammar of ${id}: $_"
                exit 1
            }
        }
        $members += 'grammars'
    }
    $languages = Join-Path $dir 'languages'
    if (Test-Path $languages) {
        Copy-Item -Recurse $languages (Join-Path $stage 'languages')
        $members += 'languages'
    }

    $archive = Join-Path $dist "$id-$version.tar.gz"
    if (Test-Path $archive) { Remove-Item -Force $archive }
    & $tar -czf $archive -C $stage @members
    if ($LASTEXITCODE -ne 0) {
        Write-Host "FAILED: tar could not pack $id"
        exit 1
    }
    $sha256 = (Get-FileHash -Algorithm SHA256 $archive).Hash.ToLowerInvariant()
    $index += [ordered]@{
        id = $id
        name = Read-TopString $manifest 'name'
        version = $version
        description = Read-TopString $manifest 'description'
        languages = Read-Languages $manifest
        archive_url = $(if ($BaseUrl -ne '') { $BaseUrl + (Split-Path -Leaf $archive) } else { ([Uri]$archive).AbsoluteUri })
        sha256 = $sha256
    }
    Write-Host "packed $id $version  $sha256"
}

$json = ConvertTo-Json -InputObject ([ordered]@{ extensions = $index }) -Depth 6
$indexFile = Join-Path $dist 'index.json'
# UTF-8 without a byte order mark.
[System.IO.File]::WriteAllText($indexFile, $json, (New-Object System.Text.UTF8Encoding $false))
Write-Host "index: $(([Uri]$indexFile).AbsoluteUri)"
