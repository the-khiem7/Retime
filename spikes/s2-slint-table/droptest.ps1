# Simulates an Explorer-style file drag (CF_HDROP via OLE) from a helper form onto the spike window.
param([string]$Exe, [string]$Folder, [string]$Log)
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class Native {
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint dx, uint dy, uint d, UIntPtr e);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindow(string c, string t);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int cx, int cy, uint f);
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
}
"@
Remove-Item $Log -ea 0
$app = Start-Process $Exe -ArgumentList '--drop-log', $Log, '--table', 'custom' -WindowStyle Normal -PassThru
while ($app.MainWindowTitle -ne "S2 table spike") { Start-Sleep -Milliseconds 50; $app.Refresh() }
Start-Sleep -Seconds 2
$app.Refresh(); $h = $app.MainWindowHandle
[void][Native]::SetWindowPos($h, [IntPtr](-1), 300, 200, 1000, 700, 0x0040)   # topmost so nothing covers the drop point
Start-Sleep -Milliseconds 500
$rect = New-Object Native+RECT
[void][Native]::GetWindowRect($h, [ref]$rect)
"rect $($rect.L) $($rect.T) $($rect.R) $($rect.B)"; $tx = [int](($rect.L + $rect.R) / 2); $ty = [int](($rect.T + $rect.B) / 2)
$form = New-Object Windows.Forms.Form
$form.StartPosition = 'Manual'; $form.Location = New-Object Drawing.Point(20, 20); $form.Size = New-Object Drawing.Size(200, 120)
$form.TopMost = $true; $form.Text = 'drag source'
$script:phase = 0
$timer = New-Object Windows.Forms.Timer; $timer.Interval = 300
$timer.Add_Tick({
  switch ($script:phase) {
    0 { [Native]::SetCursorPos($form.Left + 100, $form.Top + 70) | Out-Null; $script:phase = 1 }
    1 { [Native]::mouse_event(0x0002, 0, 0, 0, [UIntPtr]::Zero); $script:phase = 2 }       # left down
    2 { [Native]::mouse_event(0x0001, 5, 5, 0, [UIntPtr]::Zero); $script:phase = 3 }       # small move starts the drag
    3 { [Native]::SetCursorPos($tx - 40, $ty - 20) | Out-Null; $script:phase = 4 }
    4 { [Native]::SetCursorPos($tx, $ty) | Out-Null; $script:phase = 5 }
    5 { [Native]::mouse_event(0x0004, 0, 0, 0, [UIntPtr]::Zero); $script:phase = 6 }       # left up = drop
    6 { $timer.Stop(); $form.Close() }
  }
})
$form.Add_MouseDown({
  param($s, $e)
  $d = New-Object Windows.Forms.DataObject
  $c = New-Object Collections.Specialized.StringCollection; [void]$c.Add($Folder)
  $d.SetFileDropList($c)
  [void]$form.DoDragDrop($d, [Windows.Forms.DragDropEffects]::Copy)
})
$form.Add_Shown({ $timer.Start() })
[void]$form.ShowDialog()
Start-Sleep -Seconds 1
$app.Kill()
if (Test-Path $Log) { Get-Content $Log } else { 'no events logged' }




