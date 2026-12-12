$ErrorActionPreference='Stop'
Add-Type -AssemblyName PresentationCore,WindowsBase
[xml]$svg=Get-Content branding/nexus.svg -Raw
$frames=@()
foreach($size in 16,24,32,48,64,128,256,512){
    $drawing=New-Object Windows.Media.DrawingVisual
    $ctx=$drawing.RenderOpen()
    $ctx.PushTransform((New-Object Windows.Media.ScaleTransform ($size/64),($size/64)))
    foreach($part in $svg.svg.path){
        $brush=[Windows.Media.BrushConverter]::new().ConvertFromString($part.fill)
        $ctx.DrawGeometry($brush,$null,[Windows.Media.Geometry]::Parse($part.d))
    }
    $ctx.Pop()
    $ctx.Close()
    $bmp=[Windows.Media.Imaging.RenderTargetBitmap]::new($size,$size,96,96,[Windows.Media.PixelFormats]::Pbgra32)
    $bmp.Render($drawing)
    $png=[Windows.Media.Imaging.PngBitmapEncoder]::new()
    $png.Frames.Add([Windows.Media.Imaging.BitmapFrame]::Create($bmp))
    $buf=[IO.MemoryStream]::new()
    $png.Save($buf)
    [IO.File]::WriteAllBytes("$pwd\branding\nexus-$size.png",$buf.ToArray())
    if($size -le 256){$frames+=@(@{pixels=$size%256;data=$buf.ToArray()})}
}
$out=[IO.BinaryWriter]::new([IO.File]::Create("$pwd\desktop\icons\icon.ico"))
try{
    $out.Write([uint16]0);$out.Write([uint16]1);$out.Write([uint16]$frames.Count)
    $offset=6+16*$frames.Count
    foreach($f in $frames){
        $out.Write([byte]$f.pixels);$out.Write([byte]$f.pixels);$out.Write([uint16]0)
        $out.Write([uint16]1);$out.Write([uint16]32);$out.Write([uint32]$f.data.Length);$out.Write([uint32]$offset)
        $offset+=$f.data.Length
    }
    foreach($f in $frames){$out.Write([byte[]]$f.data)}
}finally{$out.Dispose()}
