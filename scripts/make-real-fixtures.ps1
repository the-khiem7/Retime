<#
.SYNOPSIS
  Builds the two encoder-made image fixtures of tests/fixtures/real/ (TST-5).

.DESCRIPTION
  photo.heic  64x48 gradient encoded by the Windows imaging component with the HEIF Image
              Extension (a real HEVC encoder and a complete HEIF container).
  photo.avif  64x48 test pattern encoded by libaom through ffmpeg (a real AV1 encoder).

  Both files are a few KB and committed, so tests need neither tool. Run this script only to
  regenerate them; it needs the HEIF Image Extension for the first file and ffmpeg on PATH for the
  second.
#>
param(
    [string]$OutDir = (Join-Path $PSScriptRoot '..\tests\fixtures\real')
)
$ErrorActionPreference = 'Stop'
New-Item -ItemType Directory -Force $OutDir | Out-Null
$OutDir = (Resolve-Path $OutDir).Path

$cs = @'
using System; using System.Runtime.InteropServices; using System.Runtime.InteropServices.ComTypes;
public static class Wic {
 [ComImport, Guid("ec5ec8a9-c395-4314-9c77-54d7a935ff70"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
 public interface IWICImagingFactory {
  void CreateDecoderFromFilename(); void CreateDecoderFromStream(); void CreateDecoderFromFileHandle(); void CreateComponentInfo(); void CreateDecoder();
  [PreserveSig] int CreateEncoder(ref Guid fmt, IntPtr vendor, out IWICBitmapEncoder enc);
 }
 [ComImport, Guid("00000103-a8f2-4877-ba0a-fd2b6645fb94"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
 public interface IWICBitmapEncoder {
  [PreserveSig] int Initialize(IStream s, int cache);
  void GetContainerFormat(); void GetEncoderInfo(); void SetColorContexts(); void SetPalette(); void SetThumbnail(); void SetPreview();
  [PreserveSig] int CreateNewFrame(out IWICBitmapFrameEncode f, ref IntPtr bag);
  [PreserveSig] int Commit();
 }
 [ComImport, Guid("00000105-a8f2-4877-ba0a-fd2b6645fb94"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
 public interface IWICBitmapFrameEncode {
  [PreserveSig] int Initialize(IntPtr bag);
  [PreserveSig] int SetSize(uint w, uint h);
  void SetResolution(double a, double b);
  [PreserveSig] int SetPixelFormat(ref Guid fmt);
  void SetColorContexts(); void SetPalette(); void SetThumbnail();
  [PreserveSig] int WritePixels(uint lines, uint stride, uint size, byte[] px);
  void WriteSource();
  [PreserveSig] int Commit();
 }
 [DllImport("shlwapi.dll", CharSet=CharSet.Unicode)] static extern int SHCreateStreamOnFileEx(string f, uint mode, uint attr, bool create, IntPtr tmpl, out IStream s);
 public static string Save(string path, Guid container, int w, int h) {
  var t = Type.GetTypeFromCLSID(new Guid("CACAF262-9370-4615-A13B-9F5539DA4C0A"));
  var fac = (IWICImagingFactory)Activator.CreateInstance(t);
  IWICBitmapEncoder enc; int hr = fac.CreateEncoder(ref container, IntPtr.Zero, out enc);
  if (hr != 0) return "CreateEncoder 0x" + hr.ToString("x");
  IStream st; hr = SHCreateStreamOnFileEx(path, 0x1001, 0x80, true, IntPtr.Zero, out st);
  if (hr != 0) return "stream 0x" + hr.ToString("x");
  hr = enc.Initialize(st, 2); if (hr != 0) return "Initialize 0x" + hr.ToString("x");
  IWICBitmapFrameEncode fr; IntPtr bag = IntPtr.Zero; hr = enc.CreateNewFrame(out fr, ref bag); if (hr != 0) return "NewFrame 0x" + hr.ToString("x");
  hr = fr.Initialize(IntPtr.Zero); if (hr != 0) return "FrameInit 0x" + hr.ToString("x");
  hr = fr.SetSize((uint)w,(uint)h); if (hr != 0) return "SetSize 0x" + hr.ToString("x");
  Guid pf = new Guid("6fddc324-4e03-4bfe-b185-3d77768dc90f");
  hr = fr.SetPixelFormat(ref pf);
  var px = new byte[w*h*4]; for (int i=0;i<w*h;i++){ px[i*4]=(byte)((i%w)*4); px[i*4+1]=(byte)((i/w)*5); px[i*4+2]=128; px[i*4+3]=255; }
  hr = fr.WritePixels((uint)h,(uint)(w*4),(uint)px.Length,px); if (hr != 0) return "WritePixels 0x" + hr.ToString("x");
  hr = fr.Commit(); if (hr != 0) return "FrameCommit 0x" + hr.ToString("x");
  hr = enc.Commit(); if (hr != 0) return "Commit 0x" + hr.ToString("x");
  st.Commit(0); Marshal.ReleaseComObject(st);
  return "ok";
 }
}
'@
Add-Type -TypeDefinition $cs
$heic = Join-Path $OutDir 'photo.heic'
Remove-Item $heic -ErrorAction SilentlyContinue
$heifContainer = [Guid]'e1e62521-6787-405b-a339-500715b5763f'
$r = [Wic]::Save($heic, $heifContainer, 64, 48)
if ($r -ne 'ok') { throw "WIC HEIF encoder failed: $r" }
Write-Host "photo.heic: $((Get-Item $heic).Length) bytes (WIC HEIF encoder)"

$avif = Join-Path $OutDir 'photo.avif'
Remove-Item $avif -ErrorAction SilentlyContinue
& ffmpeg -hide_banner -loglevel error -y -f lavfi -i 'testsrc=size=64x48:rate=1' -frames:v 1 -c:v libaom-av1 $avif
if ($LASTEXITCODE -ne 0) { throw 'ffmpeg libaom-av1 failed' }
Write-Host "photo.avif: $((Get-Item $avif).Length) bytes (libaom through ffmpeg)"
