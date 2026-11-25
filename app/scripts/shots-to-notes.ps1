# Turns one screen picture into a small JPEG and prints it as notes on the
# CI run, in pieces. Only runs when a commit message says [shots], for when
# the pictures can't be downloaded and have to be read off the run instead.
# GitHub cuts each note at 4096 characters and keeps 10 notices and 10
# warnings per step, so each picture gets its own step and is squeezed
# until it fits in 16 pieces.
param([string]$Name = 'wide-home')
Add-Type -AssemblyName System.Drawing
$jpeg = [Drawing.Imaging.ImageCodecInfo]::GetImageEncoders() | Where-Object MimeType -eq 'image/jpeg'
$file = Get-Item "screenshots/$Name.png" -ErrorAction SilentlyContinue
if (-not $file) { "No picture called $Name"; exit 0 }
$piece = 4000
$most = 16
$img = [Drawing.Image]::FromFile($file.FullName)
$b64 = $null
foreach ($try in @(@(720, 50), @(640, 45), @(560, 40), @(480, 35), @(400, 30))) {
  $w = [Math]::Min($try[0], $img.Width); $h = [int]($img.Height * $w / $img.Width)
  $bmp = New-Object Drawing.Bitmap $w, $h
  $g = [Drawing.Graphics]::FromImage($bmp)
  $g.InterpolationMode = [Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
  $g.DrawImage($img, 0, 0, $w, $h)
  $opts = New-Object Drawing.Imaging.EncoderParameters 1
  $opts.Param[0] = New-Object Drawing.Imaging.EncoderParameter ([Drawing.Imaging.Encoder]::Quality), ([long]$try[1])
  $mem = New-Object IO.MemoryStream
  $bmp.Save($mem, $jpeg, $opts)
  $g.Dispose(); $bmp.Dispose()
  $b64 = [Convert]::ToBase64String($mem.ToArray())
  "$Name at $($w) px, quality $($try[1]): $($b64.Length) characters"
  if ($b64.Length -le $piece * $most) { break }
}
$img.Dispose()
$parts = [Math]::Min($most, [Math]::Ceiling($b64.Length / $piece))
for ($i = 0; $i -lt $parts; $i++) {
  $kind = if ($i -lt 10) { 'notice' } else { 'warning' }
  $len = [Math]::Min($piece, $b64.Length - $i * $piece)
  Write-Output "::$kind title=shot $Name $($i + 1)/$parts::$($b64.Substring($i * $piece, $len))"
}
