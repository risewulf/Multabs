# What tests/pages.mjs needs from Windows. One command per line, one answer per line.
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
Add-Type -TypeDefinition @'
using System; using System.Runtime.InteropServices; using System.Text;
public struct Rect { public int Left, Top, Right, Bottom; }
public static class Win {
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr window, out Rect rect);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr window, int mode);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr window);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  delegate bool Each(IntPtr window, IntPtr data);
  [DllImport("user32.dll")] static extern bool EnumWindows(Each each, IntPtr data);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr window, out uint process);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr window);
  [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
  public static uint Front() { uint process; GetWindowThreadProcessId(GetForegroundWindow(), out process); return process; }
  public static int Count(uint wanted) {
    int count = 0;
    EnumWindows((window, data) => { uint process; GetWindowThreadProcessId(window, out process); if (process == wanted && IsWindowVisible(window)) count++; return true; }, IntPtr.Zero);
    return count;
  }
  [DllImport("user32.dll")] static extern uint MapVirtualKey(uint key, uint kind);
  [DllImport("user32.dll")] static extern void keybd_event(byte key, byte scan, uint flags, UIntPtr extra);
  // As a real keyboard does, with the place of each key. SendKeys leaves it out, and the shortcuts look at it.
  public static void Press(byte[] keys) {
    foreach (byte key in keys) { keybd_event(key, (byte)MapVirtualKey(key, 0), 0, UIntPtr.Zero); System.Threading.Thread.Sleep(20); }
    Array.Reverse(keys);
    foreach (byte key in keys) { keybd_event(key, (byte)MapVirtualKey(key, 0), 2, UIntPtr.Zero); System.Threading.Thread.Sleep(20); }
  }
  [DllImport("user32.dll")] public static extern void mouse_event(uint flags, uint x, uint y, uint data, UIntPtr extra);
}
'@
[void][Win]::SetProcessDPIAware()
$window = [IntPtr]::Zero
function Place { $r = New-Object Rect; [void][Win]::GetWindowRect($window, [ref]$r); $r }
function Copy-Screen($x, $y, $width, $height) {
  $image = New-Object Drawing.Bitmap $width, $height
  $canvas = [Drawing.Graphics]::FromImage($image)
  $canvas.CopyFromScreen($x, $y, 0, 0, $image.Size)
  $canvas.Dispose()
  $image
}
while ($null -ne ($line = [Console]::In.ReadLine())) {
  $word = $line.Split('|')
  $answer = 'ok'
  switch ($word[0]) {
    'window' {
      $window = (Get-Process -Id $word[1] -ErrorAction SilentlyContinue).MainWindowHandle
      if (-not $window -or $window -eq [IntPtr]::Zero) { $answer = 'none' } else { [void][Win]::SetForegroundWindow($window) }
    }
    'click' {
      $r = Place
      [void][Win]::SetCursorPos($r.Left + [int]$word[1], $r.Top + [int]$word[2])
      Start-Sleep -Milliseconds 30
      [Win]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); [Win]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero)
    }
    'pixel' {
      $r = Place
      # In the middle of the page, or at a place of the window.
      if ($word.Count -gt 2) { $x = $r.Left + [int]$word[1]; $y = $r.Top + [int]$word[2] }
      else { $x = [int](($r.Left + $r.Right) / 2) + 100; $y = [int](($r.Top + $r.Bottom) / 2) }
      $image = Copy-Screen $x $y 1 1
      $c = $image.GetPixel(0, 0); $image.Dispose()
      $answer = '#{0:x2}{1:x2}{2:x2}' -f $c.R, $c.G, $c.B
    }
    'size' { $r = Place; $answer = '{0}x{1}' -f ($r.Right - $r.Left), ($r.Bottom - $r.Top) }
    'picture' {
      $r = Place
      $image = Copy-Screen $r.Left $r.Top ([Math]::Max(1, $r.Right - $r.Left)) ([Math]::Max(1, $r.Bottom - $r.Top))
      $image.Save($word[1]); $image.Dispose()
    }
    'show' { [void][Win]::ShowWindow($window, [int]$word[1]); if ([int]$word[1] -notin 0, 6) { [void][Win]::SetForegroundWindow($window) } }
    'engine' {
      $list = @(Get-CimInstance Win32_Process -Filter "Name = 'msedgewebview2.exe'" | ForEach-Object { @{ id = $_.ProcessId; line = $_.CommandLine } })
      $answer = ConvertTo-Json -Compress -InputObject $list
    }
    'front' { $answer = [Win]::Front() }
    'count' { $answer = [Win]::Count([uint32]$word[1]) }
    'press' {
      $names = @{ ctrl = 0x11; shift = 0x10; alt = 0x12; enter = 0x0D; escape = 0x1B; back = 8; plus = 0x6B; space = 0x20; tab = 0x09 }
      [Win]::Press([byte[]]@($word[1].Split('+') | ForEach-Object { if ($names.ContainsKey($_)) { $names[$_] } else { [int][char]$_.ToUpper() } }))
    }
    'type' { [Windows.Forms.SendKeys]::SendWait($word[1]) }
    'end' { Stop-Process -Id $word[1] -Force -ErrorAction SilentlyContinue }
  }
  [Console]::Out.WriteLine($answer)
}
