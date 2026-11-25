# Turns the screen pictures into small JPEGs and prints them as notes on the
# CI run, in pieces. Only runs when a commit message says [shots], for when
# the pictures can't be downloaded and have to be read off the run instead.
# A step can carry 10 notices and 10 warnings, so pass one size per step.
param([string]$Size = 'wide')
Add-Type -AssemblyName System.Drawing
$jpeg = [Drawing.Imaging.ImageCodecInfo]::GetImageEncoders() | Where-Object MimeType -eq 'image/jpeg'
$opts = New-Object Drawing.Imaging.EncoderParameters 1
$opts.Param[0] = New-Object Drawing.Imaging.EncoderParameter ([Drawing.Imaging.Encoder]::Quality), 55L
$sent = 0
foreach ($file in Get-ChildItem "screenshots/$Size-*.png" | Sort-Object Name) {
  $img = [Drawing.Image]::FromFile($file.FullName)
  $w = [Math]::Min(760, $img.Width); $h = [int]($img.Height * $w / $img.Width)
  $bmp = New-Object Drawing.Bitmap $w, $h
  $g = [Drawing.Graphics]::FromImage($bmp)
  $g.InterpolationMode = [Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
  $g.DrawImage($img, 0, 0, $w, $h)
  $mem = New-Object IO.MemoryStream
  $bmp.Save($mem, $jpeg, $opts)
  $g.Dispose(); $bmp.Dispose(); $img.Dispose()
  $b64 = [Convert]::ToBase64String($mem.ToArray())
  $parts = [Math]::Ceiling($b64.Length / 50000)
  for ($i = 0; $i -lt $parts; $i++) {
    $kind = if ($sent -lt 10) { 'notice' } else { 'warning' }
    $len = [Math]::Min(50000, $b64.Length - $i * 50000)
    Write-Output "::$kind title=shot $($file.BaseName) $($i + 1)/$parts::$($b64.Substring($i * 50000, $len))"
    $sent++
  }
}
"Sent $sent pieces"
