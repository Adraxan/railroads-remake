# Puts a picture into a finished Windows program as its icon, in every size Windows asks for. It needs nothing that is
# not part of Windows, and stops when the icon is not in the program afterwards.
param([Parameter(Mandatory)][string]$Program, [Parameter(Mandatory)][string]$Picture)
$ErrorActionPreference = 'Stop'
$sizes = 16, 24, 32, 48, 64, 128, 256
$Program = (Resolve-Path -LiteralPath $Program).ProviderPath
$Picture = (Resolve-Path -LiteralPath $Picture).ProviderPath
Add-Type -AssemblyName System.Drawing
Add-Type -Namespace Win -Name Api -MemberDefinition @'
[DllImport("kernel32", CharSet = CharSet.Unicode, SetLastError = true)] public static extern IntPtr BeginUpdateResourceW(string file, bool deleteOld);
[DllImport("kernel32", SetLastError = true)] public static extern bool UpdateResourceW(IntPtr file, IntPtr type, IntPtr name, ushort language, byte[] data, int size);
[DllImport("kernel32", SetLastError = true)] public static extern bool EndUpdateResourceW(IntPtr file, bool discard);
[DllImport("kernel32", CharSet = CharSet.Unicode, SetLastError = true)] public static extern IntPtr LoadLibraryExW(string file, IntPtr zero, uint flags);
[DllImport("kernel32", SetLastError = true)] public static extern IntPtr FindResourceW(IntPtr module, IntPtr name, IntPtr type);
[DllImport("kernel32", SetLastError = true)] public static extern int SizeofResource(IntPtr module, IntPtr resource);
[DllImport("kernel32")] public static extern bool FreeLibrary(IntPtr module);
'@
function Confirm-Call($ok, $what) {
    $why = [Runtime.InteropServices.Marshal]::GetLastWin32Error()
    if ([long]$ok -eq 0) { throw "$what failed: error $why" }
}

# the picture without the empty border that macOS wants around it
$whole = New-Object Drawing.Bitmap $Picture
$left = $whole.Width; $top = $whole.Height; $right = -1; $bottom = -1
for ($y = 0; $y -lt $whole.Height; $y++) {
    for ($x = 0; $x -lt $whole.Width; $x++) {
        if ($whole.GetPixel($x, $y).A -gt 127) {
            $left = [Math]::Min($left, $x); $right = [Math]::Max($right, $x)
            $top = [Math]::Min($top, $y); $bottom = [Math]::Max($bottom, $y)
        }
    }
}
if ($right -lt 0) { throw "$Picture is empty" }

$images = foreach ($n in $sizes) {
    $small = New-Object Drawing.Bitmap $n, $n, ([Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $pen = [Drawing.Graphics]::FromImage($small)
    $pen.InterpolationMode = 'HighQualityBicubic'; $pen.PixelOffsetMode = 'HighQuality'; $pen.CompositingQuality = 'HighQuality'
    $edges = New-Object Drawing.Imaging.ImageAttributes
    $edges.SetWrapMode('TileFlipXY')
    $to = New-Object Drawing.Rectangle 0, 0, $n, $n
    $pen.DrawImage($whole, $to, $left, $top, ($right - $left + 1), ($bottom - $top + 1), 'Pixel', $edges)
    $pen.Dispose()
    $out = New-Object IO.MemoryStream
    if ($n -eq 256) {
        $small.Save($out, [Drawing.Imaging.ImageFormat]::Png)
    } else {
        # a bitmap without its file header, from the bottom up, and a mask that hides nothing
        $w = New-Object IO.BinaryWriter $out
        $w.Write([int]40); $w.Write([int]$n); $w.Write([int](2 * $n)); $w.Write([int16]1); $w.Write([int16]32)
        1..6 | ForEach-Object { $w.Write([int]0) }
        for ($y = $n - 1; $y -ge 0; $y--) { for ($x = 0; $x -lt $n; $x++) { $w.Write($small.GetPixel($x, $y).ToArgb()) } }
        $w.Write((New-Object byte[] ([int]([Math]::Ceiling($n / 32) * 4 * $n))))
        $w.Flush()
    }
    $small.Dispose()
    , $out.ToArray()
}
$whole.Dispose()

# the list of the sizes, then every size under its number
$list = New-Object IO.MemoryStream
$w = New-Object IO.BinaryWriter $list
$w.Write([int16]0); $w.Write([int16]1); $w.Write([int16]$sizes.Count)
for ($i = 0; $i -lt $sizes.Count; $i++) {
    $side = [byte]($sizes[$i] % 256)
    $w.Write($side); $w.Write($side); $w.Write([int16]0); $w.Write([int16]1); $w.Write([int16]32)
    $w.Write([int]$images[$i].Length); $w.Write([int16]($i + 1))
}
$w.Flush()
$icon = [IntPtr]3; $group = [IntPtr]14
$file = [Win.Api]::BeginUpdateResourceW($Program, $false)
Confirm-Call $file 'Opening the program'
for ($i = 0; $i -lt $sizes.Count; $i++) {
    Confirm-Call ([Win.Api]::UpdateResourceW($file, $icon, [IntPtr]($i + 1), 0, $images[$i], $images[$i].Length)) "Adding size $($sizes[$i])"
}
Confirm-Call ([Win.Api]::UpdateResourceW($file, $group, [IntPtr]1, 0, $list.ToArray(), [int]$list.Length)) 'Adding the list of sizes'
Confirm-Call ([Win.Api]::EndUpdateResourceW($file, $false)) 'Writing the program'

$module = [Win.Api]::LoadLibraryExW($Program, [IntPtr]::Zero, 2)
Confirm-Call $module 'Reading the program again'
$found = [Win.Api]::FindResourceW($module, [IntPtr]1, $group)
Confirm-Call $found 'Finding the icon'
for ($i = 0; $i -lt $sizes.Count; $i++) {
    $one = [Win.Api]::FindResourceW($module, [IntPtr]($i + 1), $icon)
    Confirm-Call $one "Finding size $($sizes[$i])"
    if ([Win.Api]::SizeofResource($module, $one) -ne $images[$i].Length) { throw "Size $($sizes[$i]) is not whole" }
}
[void][Win.Api]::FreeLibrary($module)
"icon in $([IO.Path]::GetFileName($Program)): $($sizes -join ', ')"
