# Saves the pictures of a part of a video, with the tools of Windows itself. make.py uses it.
param([string]$video,[string]$out,[double]$from,[double]$to,[double]$fps,[int]$w,[int]$h)
$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.Runtime.WindowsRuntime
$null=[Windows.Storage.StorageFile,Windows.Storage,ContentType=WindowsRuntime]
$null=[Windows.Media.Editing.MediaClip,Windows.Media.Editing,ContentType=WindowsRuntime]
$null=[Windows.Media.Editing.MediaComposition,Windows.Media.Editing,ContentType=WindowsRuntime]
$null=[Windows.Graphics.Imaging.ImageStream,Windows.Graphics.Imaging,ContentType=WindowsRuntime]
$m=([System.WindowsRuntimeSystemExtensions].GetMethods()|?{$_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1'})[0]
function Await($op,$type){ $t=$m.MakeGenericMethod($type).Invoke($null,@($op)); $t.Wait()|Out-Null; $t.Result }
$file=Await ([Windows.Storage.StorageFile]::GetFileFromPathAsync($video)) ([Windows.Storage.StorageFile])
$clip=Await ([Windows.Media.Editing.MediaClip]::CreateFromFileAsync($file)) ([Windows.Media.Editing.MediaClip])
$p=$clip.GetVideoEncodingProperties()
"length $($clip.OriginalDuration.TotalSeconds) size $($p.Width)x$($p.Height) fps $($p.FrameRate.Numerator)/$($p.FrameRate.Denominator) $($p.Subtype) audio $($clip.EmbeddedAudioTracks.Count)"
$c=New-Object Windows.Media.Editing.MediaComposition
[System.Collections.Generic.ICollection[Windows.Media.Editing.MediaClip]].GetMethod('Add').Invoke($c.Clips,@($clip))|Out-Null
New-Item -ItemType Directory -Force $out|Out-Null
$i=0
for($t=$from;$t -lt [Math]::Min($to,$clip.OriginalDuration.TotalSeconds);$t=$from+$i/$fps){
 $s=Await ($c.GetThumbnailAsync([TimeSpan]::FromSeconds($t),$w,$h,[Windows.Media.Editing.VideoFramePrecision]::NearestFrame)) ([Windows.Graphics.Imaging.ImageStream])
 $r=[System.IO.WindowsRuntimeStreamExtensions]::AsStreamForRead($s)
 $f=[IO.File]::Create((Join-Path $out ('{0:0000}.png' -f $i))); $r.CopyTo($f); $f.Close(); $r.Dispose(); $i++
}
"frames $i"
