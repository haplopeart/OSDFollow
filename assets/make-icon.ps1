# Renders every icon size this project needs from one set of numbers.
#
#   powershell -File assets\make-icon.ps1
#
# ImageMagick draws the shapes directly rather than parsing SVG: no librsvg delegate to depend on,
# and the same numbers produce the same pixels on any machine. Commit the output; rerun this only if
# the design changes.
#
# The design is this rebuild's own: a dark log window, most rows plain grey, one error row red with
# pale-yellow text and one warning row yellow with dark text (the colours CMTrace paints, not its
# artwork), and a green chevron for the live follow. Nothing here is lifted from the original binary.

$ErrorActionPreference = 'Stop'
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$out = Join-Path $here 'png'
Remove-Item -Recurse -Force $out -EA SilentlyContinue
New-Item -ItemType Directory -Path $out | Out-Null

# Colours
$bg = '#23272F'          # window
$row = '#8A93A0'         # a plain row of text
$errBg = '#C00000'       # error row background, as the original paints it
$errTx = '#FFFF6B'       # error row text
$warnBg = '#FFD400'      # warning row background
$warnTx = '#2B2B00'      # warning row text
$tail = '#3DDC84'        # live-follow chevron

# Geometry, all on a 512 grid: five rows, third is the error, fourth the warning.
$pad = 72
$rowH = 44
$rowGap = 26
$rows = @(
    @{ kind = 'plain'; w = 300 },
    @{ kind = 'plain'; w = 232 },
    @{ kind = 'error'; w = 0 },
    @{ kind = 'warn';  w = 0 },
    @{ kind = 'plain'; w = 196 }
)

function Get-Draw([int]$size) {
    # Everything is scaled from the 512 grid to the requested size.
    $k = $size / 512.0
    $d = New-Object System.Collections.Generic.List[string]
    $s = { param($v) [math]::Round($v * $k, 2) }

    # Window
    $d.Add("fill $bg")
    $d.Add("stroke none")
    $d.Add("roundrectangle $(& $s 8),$(& $s 8) $(& $s 504),$(& $s 504) $(& $s 96),$(& $s 96)")

    $y = $pad
    $i = 0
    foreach ($r in $rows) {
        switch ($r.kind) {
            'plain' {
                $d.Add("fill $row")
                $d.Add("roundrectangle $(& $s $pad),$(& $s $y) $(& $s ($pad + $r.w)),$(& $s ($y + $rowH)) $(& $s 14),$(& $s 14)")
            }
            'error' {
                $d.Add("fill $errBg")
                $d.Add("roundrectangle $(& $s 48),$(& $s ($y - 8)) $(& $s 464),$(& $s ($y + $rowH + 8)) $(& $s 16),$(& $s 16)")
                $d.Add("fill $errTx")
                $x = 76
                foreach ($w in @(150, 96, 60)) {
                    $d.Add("roundrectangle $(& $s $x),$(& $s ($y + 12)) $(& $s ($x + $w)),$(& $s ($y + $rowH - 12)) $(& $s 8),$(& $s 8)")
                    $x += $w + 26
                }
            }
            'warn' {
                $d.Add("fill $warnBg")
                $d.Add("roundrectangle $(& $s 48),$(& $s ($y - 8)) $(& $s 464),$(& $s ($y + $rowH + 8)) $(& $s 16),$(& $s 16)")
                $d.Add("fill $warnTx")
                $x = 76
                foreach ($w in @(210, 120)) {
                    $d.Add("roundrectangle $(& $s $x),$(& $s ($y + 12)) $(& $s ($x + $w)),$(& $s ($y + $rowH - 12)) $(& $s 8),$(& $s 8)")
                    $x += $w + 26
                }
            }
        }
        $y += $rowH + $rowGap
        $i++
    }

    # Live-follow chevron, bottom right, on a dark disc so it stays legible on a light taskbar.
    $d.Add("fill $bg")
    $d.Add("roundrectangle $(& $s 300),$(& $s 366) $(& $s 464),$(& $s 470) $(& $s 40),$(& $s 40)")
    $d.Add("fill none")
    $d.Add("stroke $tail")
    $t = [math]::Max(10, [math]::Round(30 * $k))
    $d.Add("stroke-width $t")
    $d.Add("stroke-linecap round")
    $d.Add("stroke-linejoin round")
    $d.Add("polyline $(& $s 344),$(& $s 392) $(& $s 384),$(& $s 418) $(& $s 344),$(& $s 444)")
    return $d.ToArray()
}

$sizes = 16, 20, 24, 32, 40, 48, 64, 96, 128, 256, 512, 1024
foreach ($n in $sizes) {
    # One -draw takes one string of `;`-separated primitives; passing them as separate arguments
    # makes ImageMagick read the next one as a filename.
    & magick -size "${n}x${n}" xc:none -draw ((Get-Draw $n) -join '; ') "$out\icon-$n.png"
    if ($LASTEXITCODE) { throw "magick failed at $n px" }
}

# Windows shell icon: the sizes Explorer and the uninstall entry actually ask for.
& magick "$out\icon-16.png" "$out\icon-24.png" "$out\icon-32.png" "$out\icon-48.png" `
    "$out\icon-64.png" "$out\icon-128.png" "$out\icon-256.png" (Join-Path $here 'OSDFollow.ico')
if ($LASTEXITCODE) { throw 'ico failed' }

# macOS bundle icon. `iconutil` on a Mac builds this from an .iconset folder, and ImageMagick's ICNS
# writer keeps only one frame, so the container is written here: ICNS is a magic number, a big-endian
# total length, then one entry per icon (four-character type, big-endian length, PNG bytes).
$entries = [ordered]@{
    ic11 = "$out\icon-32.png"    # 16 pt at 2x
    ic12 = "$out\icon-64.png"    # 32 pt at 2x
    ic07 = "$out\icon-128.png"   # 128 pt
    ic08 = "$out\icon-256.png"   # 128 pt at 2x
    ic09 = "$out\icon-512.png"   # 256 pt
    ic10 = "$out\icon-1024.png"  # 256 pt at 2x
    ic13 = "$out\icon-256.png"   # 128 pt at 2x, the name Finder prefers
    ic14 = "$out\icon-512.png"   # 256 pt at 2x
}
function Get-BE([uint32]$v) {
    [byte[]]@((($v -shr 24) -band 0xFF), (($v -shr 16) -band 0xFF), (($v -shr 8) -band 0xFF), ($v -band 0xFF))
}
$body = New-Object System.IO.MemoryStream
foreach ($key in $entries.Keys) {
    $png = [IO.File]::ReadAllBytes($entries[$key])
    $head = [Text.Encoding]::ASCII.GetBytes($key) + (Get-BE ($png.Length + 8))
    $body.Write($head, 0, $head.Length)
    $body.Write($png, 0, $png.Length)
}
$stream = New-Object IO.FileStream((Join-Path $here 'OSDFollow.icns'), [IO.FileMode]::Create)
$magic = [Text.Encoding]::ASCII.GetBytes('icns') + (Get-BE ([uint32]($body.Length + 8)))
$stream.Write($magic, 0, $magic.Length)
$buf = $body.ToArray()
$stream.Write($buf, 0, $buf.Length)
$stream.Close()
if ($LASTEXITCODE) { throw 'icns failed' }

# The window icon is decoded at run time from this one.
Copy-Item "$out\icon-32.png" (Join-Path $here 'icon-32.png') -Force
Copy-Item "$out\icon-256.png" (Join-Path $here 'icon-256.png') -Force

& magick identify (Join-Path $here 'OSDFollow.ico')
& magick identify (Join-Path $here 'OSDFollow.icns')
"icons written to $here"
