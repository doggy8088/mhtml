# End-to-end test of an installed reader: double-click and space bar, in a real
# File Explorer window.
#
#   pwsh windows/test/e2e.ps1 -Reader "$env:LOCALAPPDATA\Programs\mhtml\mhtml-reader.exe"
#
# It types on the real keyboard queue, so on a computer somebody uses add
# -Idle 30: it then waits for 30 idle seconds, checks the front window before
# every key, and stops as soon as the mouse or keyboard is touched.
param(
    [Parameter(Mandatory)][string]$Reader,
    [string]$Out = "$PSScriptRoot\..\dist\e2e",
    [int]$Idle = 0
)
$ErrorActionPreference = 'Stop'
Add-Type -ReferencedAssemblies System.Collections -TypeDefinition @'
using System; using System.Text; using System.Collections.Generic; using System.Runtime.InteropServices;
public static class Win {
  [StructLayout(LayoutKind.Sequential)] struct LastInput { public uint Size, Time; }
  [StructLayout(LayoutKind.Sequential)] public struct Rect { public int Left, Top, Right, Bottom; }
  [StructLayout(LayoutKind.Sequential)] struct KeyInput { public ushort Key, Scan; public uint Flags, Time; public IntPtr Extra; public uint Pad1, Pad2; }
  [StructLayout(LayoutKind.Sequential)] struct Input { public uint Type; public KeyInput Data; }
  delegate bool Each(IntPtr window, IntPtr data);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr FindWindowEx(IntPtr parent, IntPtr after, string name, string title);
  [DllImport("user32.dll")] static extern bool GetLastInputInfo(ref LastInput info);
  [DllImport("user32.dll")] static extern uint SendInput(uint count, Input[] inputs, int size);
  [DllImport("user32.dll")] static extern bool EnumWindows(Each each, IntPtr data);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr window);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr window, out uint process);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr window, StringBuilder text, int size);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr window, StringBuilder text, int size);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr window);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr window, out Rect rect);
  [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr window, IntPtr dc, uint flags);
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr window, uint message, IntPtr w, IntPtr l);
  public static uint InputTime() { var info = new LastInput { Size = 8 }; GetLastInputInfo(ref info); return info.Time; }
  public static double IdleSeconds() { return (uint)(Environment.TickCount - (int)InputTime()) / 1000.0; }
  public static string Class(IntPtr window) { var text = new StringBuilder(99); GetClassName(window, text, 99); return text.ToString(); }
  public static string Title(IntPtr window) { var text = new StringBuilder(300); GetWindowText(window, text, 300); return text.ToString(); }
  static void Send(ushort key, uint flags) {
    var input = new Input { Type = 1 }; input.Data.Key = key; input.Data.Flags = flags;
    SendInput(1, new[] { input }, Marshal.SizeOf(typeof(Input)));
  }
  public static void Press(ushort key, ushort modifier = 0) {
    if (modifier != 0) Send(modifier, 0);
    Send(key, 0); Send(key, 2);
    if (modifier != 0) Send(modifier, 2);
  }
  // Visible windows, front to back.
  public static List<IntPtr> Stack() {
    var all = new List<IntPtr>();
    EnumWindows((window, data) => { if (IsWindowVisible(window)) all.Add(window); return true; }, IntPtr.Zero);
    return all;
  }
  public static int Browsers(IntPtr window) {
    var count = 0;
    for (var child = IntPtr.Zero; (child = FindWindowEx(window, child, "Chrome_WidgetWin_0", null)) != IntPtr.Zero;) count++;
    return count;
  }
  public static IntPtr Find(uint process) {
    foreach (var window in Stack()) { uint owner; GetWindowThreadProcessId(window, out owner); if (owner == process && Class(window) == "mhtml-reader") return window; }
    return IntPtr.Zero;
  }
}
'@
Add-Type -AssemblyName System.Drawing

$none = [IntPtr]::Zero
$script:failed = 0
function Check([string]$name, [bool]$ok, $note = '') {
    if (-not $ok) { $script:failed++ }
    Write-Host "$(if ($ok) { 'PASS' } else { 'FAIL' })  $name  $note"
}
function Wait-Until([scriptblock]$condition, [int]$milliseconds = 15000) {
    $clock = [Diagnostics.Stopwatch]::StartNew()
    while ($clock.ElapsedMilliseconds -lt $milliseconds) {
        if (& $condition) { return [int]$clock.ElapsedMilliseconds }
        Start-Sleep -Milliseconds 10
    }
    return -1
}
function Save-Window([IntPtr]$window, [string]$name) {
    Start-Sleep -Milliseconds 600
    $rect = New-Object Win+Rect
    [void][Win]::GetWindowRect($window, [ref]$rect)
    $image = New-Object System.Drawing.Bitmap ($rect.Right - $rect.Left), ($rect.Bottom - $rect.Top)
    $graphics = [System.Drawing.Graphics]::FromImage($image)
    $dc = $graphics.GetHdc()
    [void][Win]::PrintWindow($window, $dc, 2)
    $graphics.ReleaseHdc($dc); $graphics.Dispose()
    $image.Save("$Out\$name.png"); $image.Dispose()
}

while ([Win]::IdleSeconds() -lt $Idle) { Start-Sleep 1 }
New-Item -ItemType Directory -Force $Out | Out-Null
$Out = (Resolve-Path $Out).Path
$docs = "$Out\文件 docs"
New-Item -ItemType Directory -Force $docs | Out-Null
Set-Content "$docs\a 第一份.md" "# 第一份`n`n**重點：**內容`n`n``````mermaid`nflowchart LR`n  A[甲] --> B[乙]`n``````" -Encoding utf8NoBOM
Set-Content "$docs\b 第二份.md" "# 第二份`n`n- [x] 完成`n" -Encoding utf8NoBOM
Set-Content "$docs\c.txt" 'text'
# Files from mail and the web carry this mark.
Set-Content "$docs\a 第一份.md" -Stream Zone.Identifier "[ZoneTransfer]`r`nZoneId=3"

$background = Get-Process mhtml-reader -ErrorAction SilentlyContinue |
    Where-Object { [Win]::Find($_.Id) -eq $none } | Select-Object -First 1
$started = -not $background
if ($started) { $background = Start-Process $Reader '--background' -PassThru }
$folder = $null
try {
    $shell = New-Object -ComObject Shell.Application
    Start-Process explorer.exe "`"$docs`""
    $script:folder = $null
    [void](Wait-Until {
            $script:folder = $shell.Windows() | Where-Object { try { $_.Document.Folder.Self.Path -eq $docs } catch { $false } } | Select-Object -First 1
            $null -ne $script:folder
        } 30000)
    $explorer = [IntPtr]$folder.HWND
    [void](Wait-Until { [void][Win]::SetForegroundWindow($explorer); [Win]::GetForegroundWindow() -eq $explorer })
    Check 'File Explorer is in front' ([Win]::GetForegroundWindow() -eq $explorer) ([Win]::Class($explorer))
    Start-Sleep 1
    $script:last = [Win]::InputTime()

    function Press-Key([uint16]$key) {
        if ($Idle -and [Win]::InputTime() -ne $script:last) { throw 'Stopped: somebody is using the computer.' }
        if ([Win]::GetForegroundWindow() -ne $explorer) { throw "Stopped: $([Win]::Class([Win]::GetForegroundWindow())) came to the front." }
        [Win]::Press($key)
        Start-Sleep -Milliseconds 20
        $script:last = [Win]::InputTime()
    }
    function Select-File([string]$name) {
        $folder.Document.SelectItem($folder.Document.Folder.ParseName($name), 1 + 4 + 8 + 16)
        Start-Sleep -Milliseconds 400
    }
    function Get-Preview { [Win]::Find($background.Id) }
    function Wait-Title([string]$title) { Wait-Until { [Win]::Title((Get-Preview)) -eq $title } 5000 }
    $enter = 0x0D; $space = 0x20; $escape = 0x1B; $up = 0x26; $f2 = 0x71; $b = 0x42

    # Enter does the same as a double-click.
    $known = (Get-Process mhtml-reader -ErrorAction SilentlyContinue).Id
    $script:document = $none
    Select-File 'a 第一份.md'
    Press-Key $enter
    $time = Wait-Until {
        foreach ($process in Get-Process mhtml-reader -ErrorAction SilentlyContinue) {
            if ($known -notcontains $process.Id) { $script:document = [Win]::Find($process.Id) }
        }
        $script:document -ne $none
    } 30000
    Check 'a double-click opens the reader' ($time -ge 0) "$time ms"
    $time = Wait-Until { [Win]::Title($document) -eq '第一份 - a 第一份.md' } 20000
    Check 'with the document in it' ($time -ge 0) "+$time ms  $([Win]::Title($document))"
    Check 'in front' ([Win]::GetForegroundWindow() -eq $document) ([Win]::Class([Win]::GetForegroundWindow()))
    Save-Window $document 'document'
    if ([Win]::GetForegroundWindow() -eq $document) { [Win]::Press(0x57, 0x11) }
    Check 'Ctrl+W closes it' ((Wait-Until { [Win]::Title($document) -eq '' } 3000) -ge 0)
    [void](Wait-Until { [void][Win]::SetForegroundWindow($explorer); [Win]::GetForegroundWindow() -eq $explorer } 5000)
    Start-Sleep -Milliseconds 500
    $script:last = [Win]::InputTime()

    # Another file is chosen while the browser is still starting.
    Select-File 'a 第一份.md'
    Press-Key $space
    Start-Sleep -Milliseconds 150
    $folder.Document.SelectItem($folder.Document.Folder.ParseName('b 第二份.md'), 1 + 4 + 8 + 16)
    $time = Wait-Title '第二份 - b 第二份.md'
    Check 'space opens a preview' ($time -ge 0) "$time ms  $([Win]::Title((Get-Preview)))"
    Start-Sleep 1
    Check 'with one browser in it' ([Win]::Browsers((Get-Preview)) -eq 1) ([Win]::Browsers((Get-Preview)))
    Select-File 'a 第一份.md'
    Check 'the preview follows the selection' ((Wait-Title '第一份 - a 第一份.md') -ge 0)
    Check 'File Explorer keeps the keyboard' ([Win]::GetForegroundWindow() -eq $explorer)
    $stack = [Win]::Stack()
    Check 'the preview is above File Explorer' ($stack.IndexOf((Get-Preview)) -lt $stack.IndexOf($explorer))
    Save-Window (Get-Preview) 'preview'
    Select-File 'b 第二份.md'
    [void](Wait-Title '第二份 - b 第二份.md')
    Press-Key $up
    Check 'the preview follows the arrow keys' ((Wait-Title '第一份 - a 第一份.md') -ge 0)
    Press-Key $space
    Check 'space closes it' ((Wait-Until { (Get-Preview) -eq $none } 3000) -ge 0)
    Press-Key $space
    $time = Wait-Title '第一份 - a 第一份.md'
    Check 'space opens it again' ($time -ge 0) "$time ms"
    Press-Key $escape
    Check 'escape closes it' ((Wait-Until { (Get-Preview) -eq $none } 3000) -ge 0)

    Select-File 'c.txt'
    Press-Key $space
    Start-Sleep 1
    Check 'other files are left alone' ((Get-Preview) -eq $none)
    Select-File 'a 第一份.md'
    Press-Key $b
    Start-Sleep -Milliseconds 150
    Press-Key $space
    Start-Sleep 1
    Check 'a space in a typed name is left alone' ((Get-Preview) -eq $none)
    Select-File 'a 第一份.md'
    Press-Key $f2
    Start-Sleep -Milliseconds 600
    Press-Key $space
    Start-Sleep 1
    Check 'a space while renaming is left alone' ((Get-Preview) -eq $none)
    Press-Key $escape
} finally {
    if ($folder) { $folder.Quit() }
    if ($started) { Stop-Process -Id $background.Id -Force -ErrorAction SilentlyContinue }
}
if ($failed) { throw "$failed checks failed" }
