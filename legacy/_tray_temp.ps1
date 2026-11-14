Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
$script:frameworkReferences = @([System.Windows.Forms.Form].Assembly.Location, [System.Drawing.Icon].Assembly.Location)

# Keep one tray process per interactive Windows session.
$script:instanceMutex = New-Object System.Threading.Mutex($false, 'Local\QuickResTray')
try {
    $script:ownsInstanceMutex = $script:instanceMutex.WaitOne(0)
} catch [System.Threading.AbandonedMutexException] {
    $script:ownsInstanceMutex = $true
}
if (-not $script:ownsInstanceMutex) {
    $script:instanceMutex.Dispose()
    exit 0
}

Add-Type -TypeDefinition @"
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Windows.Forms;

public class QuickResHotkeyForm : Form
{
    [DllImport("user32.dll", SetLastError = true)]
    public static extern bool RegisterHotKey(IntPtr hWnd, int id, uint modifiers, uint key);
    [DllImport("user32.dll", SetLastError = true)]
    public static extern bool UnregisterHotKey(IntPtr hWnd, int id);

    public readonly Dictionary<int, string> Resolutions = new Dictionary<int, string>();
    private readonly string nircmdPath;

    public QuickResHotkeyForm(string executable)
    {
        nircmdPath = executable;
        ShowInTaskbar = false;
        WindowState = FormWindowState.Minimized;
        Load += (sender, args) => Hide();
    }

    protected override void WndProc(ref Message message)
    {
        if (message.Msg == 0x0312)
        {
            string args;
            if (Resolutions.TryGetValue(message.WParam.ToInt32(), out args))
            {
                try
                {
                    Process.Start(new ProcessStartInfo {
                        FileName = nircmdPath,
                        Arguments = "setdisplay " + args,
                        UseShellExecute = false,
                        CreateNoWindow = true
                    });
                }
                catch { }
            }
        }
        base.WndProc(ref message);
    }
}
"@ -ReferencedAssemblies $script:frameworkReferences

$script:appDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$script:nircmdPath = Join-Path $script:appDir 'nircmd.exe'
$script:monitorScriptPath = Join-Path $script:appDir 'toggle-monitor.ps1'
$script:configPath = Join-Path $script:appDir 'settings.json'
$script:presets = @(
    [pscustomobject]@{ Name = '1920 x 1080 (Full HD)'; Size = '1920 1080 32' },
    [pscustomobject]@{ Name = '1440 x 1080'; Size = '1440 1080 32' },
    [pscustomobject]@{ Name = '1280 x 960'; Size = '1280 960 32' },
    [pscustomobject]@{ Name = '1080 x 1080'; Size = '1080 1080 32' },
    [pscustomobject]@{ Name = '1024 x 1024'; Size = '1024 1024 32' }
)
$script:modifierOptions = [ordered]@{
    'None' = 0; 'Ctrl' = 2; 'Alt' = 1; 'Shift' = 4;
    'Ctrl+Alt' = 3; 'Ctrl+Shift' = 6; 'Alt+Shift' = 5;
    'Ctrl+Alt+Shift' = 7; 'Win' = 8; 'Ctrl+Win' = 10; 'Alt+Win' = 9
}
$script:keyOptions = @('None') + @(65..90 | ForEach-Object { [string][char]$_ }) + @(0..9 | ForEach-Object { "D$_" }) + @(1..12 | ForEach-Object { "F$_" })
$script:settings = @{}
if (Test-Path $script:configPath) {
    try {
        $loaded = Get-Content -Raw -LiteralPath $script:configPath | ConvertFrom-Json
        foreach ($property in $loaded.PSObject.Properties) { $script:settings[$property.Name] = $property.Value }
    } catch { $script:settings = @{} }
}

$script:window = New-Object -TypeName QuickResHotkeyForm -ArgumentList $script:nircmdPath
$script:registeredIds = @()
$script:failedShortcuts = @{}
function Register-ConfiguredHotkeys {
    foreach ($id in $script:registeredIds) { [QuickResHotkeyForm]::UnregisterHotKey($script:window.Handle, $id) | Out-Null }
    $script:registeredIds = @()
    $script:failedShortcuts = @{}
    $script:window.Resolutions.Clear()
    for ($i = 0; $i -lt $script:presets.Count; $i++) {
        $preset = $script:presets[$i]
        $shortcut = $script:settings[$preset.Size]
        if (-not $shortcut -or $shortcut.Key -eq 'None' -or -not $shortcut.Modifier) { continue }
        try {
            $key = [uint32][System.Enum]::Parse([System.Windows.Forms.Keys], [string]$shortcut.Key)
            $modifier = [uint32]$script:modifierOptions[[string]$shortcut.Modifier]
            $id = $i + 1
            if ([QuickResHotkeyForm]::RegisterHotKey($script:window.Handle, $id, $modifier, $key)) {
                $script:registeredIds += $id
                $script:window.Resolutions[$id] = $preset.Size
            } else { $script:failedShortcuts[$preset.Size] = $true }
        } catch { }
    }
}

function Save-Settings {
    $tempPath = "$($script:configPath).tmp"
    try {
        $script:settings | ConvertTo-Json -Depth 4 | Set-Content -LiteralPath $tempPath -Encoding UTF8
        if (Test-Path -LiteralPath $script:configPath) {
            [System.IO.File]::Replace($tempPath, $script:configPath, $null)
        } else {
            [System.IO.File]::Move($tempPath, $script:configPath)
        }
    } finally {
        if (Test-Path -LiteralPath $tempPath) { Remove-Item -LiteralPath $tempPath -Force }
    }
    Register-ConfiguredHotkeys
    Update-MenuLabels
}

function Update-MenuLabels {
    for ($i = 0; $i -lt $script:presets.Count; $i++) {
        $preset = $script:presets[$i]
        $item = $script:resolutionItems[$i]
        $shortcut = $script:settings[$preset.Size]
        $displayName = $preset.Name
        if ($shortcut -and $shortcut.Key -ne 'None' -and $shortcut.Name -and $shortcut.Name -ne $preset.Name) {
            $displayName = "$($shortcut.Name) - $($preset.Name)"
        }
        if ($shortcut -and $shortcut.Key -ne 'None' -and $shortcut.Modifier) {
            $item.Text = "$displayName  [$($shortcut.Modifier)+$($shortcut.Key)]"
        } else { $item.Text = $displayName }
        if ($script:failedShortcuts.ContainsKey($preset.Size)) {
            $item.Text += ' (shortcut unavailable)'
        }
    }
}

$script:monitorSnapshot = $null
$script:monitorPowerShell = $null
$script:monitorAsync = $null
$script:monitorRefreshRunning = $false
$script:monitorLastRefresh = [datetime]::MinValue

function Start-MonitorRefresh {
    if ($script:monitorRefreshRunning) { return }

    $script:monitorPowerShell = [System.Management.Automation.PowerShell]::Create()
    $null = $script:monitorPowerShell.AddScript({
        param($friendlyName)
        try {
            $devices = @(Get-PnpDevice -Class Monitor -ErrorAction Stop | Where-Object { $_.FriendlyName -eq $friendlyName })
            if ($devices.Count -eq 0) { return [pscustomobject]@{ State = 'Missing' } }
            if ($devices.Count -gt 1) { return [pscustomobject]@{ State = 'Multiple' } }

            $device = $devices[0]
            if ($device.Problem -eq 22) { return [pscustomobject]@{ State = 'Disabled' } }
            if ($device.Status -eq 'OK') { return [pscustomobject]@{ State = 'Enabled' } }
            return [pscustomobject]@{ State = 'Unavailable'; Status = [string]$device.Status }
        } catch {
            return [pscustomobject]@{ State = 'Unavailable'; Status = 'status unavailable' }
        }
    }).AddArgument('Integrated Monitor')

    try {
        $script:monitorAsync = $script:monitorPowerShell.BeginInvoke()
        $script:monitorRefreshRunning = $true
    } catch {
        $script:monitorSnapshot = [pscustomobject]@{ State = 'Unavailable'; Status = 'status unavailable' }
        $script:monitorLastRefresh = Get-Date
        $script:monitorPowerShell.Dispose()
        $script:monitorPowerShell = $null
        Set-MonitorMenuItem
    }
}

function Complete-MonitorRefresh {
    if (-not $script:monitorRefreshRunning -or -not $script:monitorAsync.IsCompleted) { return }

    try {
        $result = @($script:monitorPowerShell.EndInvoke($script:monitorAsync))
        if ($result.Count -gt 0) {
            $script:monitorSnapshot = $result[0]
        } else {
            $script:monitorSnapshot = [pscustomobject]@{ State = 'Unavailable'; Status = 'status unavailable' }
        }
    } catch {
        $script:monitorSnapshot = [pscustomobject]@{ State = 'Unavailable'; Status = 'status unavailable' }
    } finally {
        $script:monitorPowerShell.Dispose()
        $script:monitorPowerShell = $null
        $script:monitorAsync = $null
        $script:monitorRefreshRunning = $false
        $script:monitorLastRefresh = Get-Date
    }

    Set-MonitorMenuItem
}

function Set-MonitorMenuItem {
    if ($null -eq $script:monitorSnapshot) {
        $script:monitorItem.Text = 'Integrated Monitor (checking...)'
        $script:monitorItem.Enabled = $false
        $script:monitorItem.Tag = $null
        return
    }

    switch ([string]$script:monitorSnapshot.State) {
        'Missing' {
            $script:monitorItem.Text = 'Integrated Monitor (not found)'
            $script:monitorItem.Enabled = $false
            $script:monitorItem.Tag = $null
        }
        'Multiple' {
            $script:monitorItem.Text = 'Integrated Monitor (multiple devices found)'
            $script:monitorItem.Enabled = $false
            $script:monitorItem.Tag = $null
        }
        'Disabled' {
            $script:monitorItem.Text = 'Enable Integrated Monitor'
            $script:monitorItem.Enabled = $true
            $script:monitorItem.Tag = 'Enable'
        }
        'Enabled' {
            $script:monitorItem.Text = 'Disable Integrated Monitor'
            $script:monitorItem.Enabled = $true
            $script:monitorItem.Tag = 'Disable'
        }
        default {
            $status = if ($script:monitorSnapshot.Status) { $script:monitorSnapshot.Status } else { 'unavailable' }
            $script:monitorItem.Text = "Integrated Monitor (status: $status)"
            $script:monitorItem.Enabled = $false
            $script:monitorItem.Tag = $null
        }
    }
}

function Update-MonitorMenuItem {
    Start-MonitorRefresh
    if ($script:monitorRefreshRunning) {
        $script:monitorItem.Text = 'Integrated Monitor (checking...)'
        $script:monitorItem.Enabled = $false
        $script:monitorItem.Tag = $null
    } else {
        Set-MonitorMenuItem
    }
}

function Invoke-MonitorToggle {
    $action = [string]$script:monitorItem.Tag
    if ($action -notin @('Enable', 'Disable')) { return }

    $arguments = '-NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File "{0}" -Action {1}' -f $script:monitorScriptPath, $action
    try {
        Start-Process -FilePath (Join-Path $PSHOME 'powershell.exe') -ArgumentList $arguments -Verb RunAs -WindowStyle Hidden
    } catch {
        [System.Windows.Forms.MessageBox]::Show(
            'Windows did not start the elevated device command. If you canceled the UAC prompt, the monitor was not changed.',
            'QuickRes', [System.Windows.Forms.MessageBoxButtons]::OK, [System.Windows.Forms.MessageBoxIcon]::Information
        ) | Out-Null
    }
}

function Show-ShortcutSettings {
    $dialog = New-Object System.Windows.Forms.Form
    $dialog.Text = 'QuickRes - Shortcut settings'
    $dialog.Size = New-Object System.Drawing.Size(620, 310)
    $dialog.StartPosition = 'CenterScreen'
    $dialog.FormBorderStyle = 'FixedDialog'
    $dialog.MaximizeBox = $false
    $dialog.MinimizeBox = $false

    $header = New-Object System.Windows.Forms.Label
    $header.Text = 'Set a shortcut name, modifier and key for each resolution. Select None to disable it.'
    $header.AutoSize = $false
    $header.Location = New-Object System.Drawing.Point(14, 14)
    $header.Size = New-Object System.Drawing.Size(580, 34)
    $dialog.Controls.Add($header)

    $rows = @()
    for ($i = 0; $i -lt $script:presets.Count; $i++) {
        $preset = $script:presets[$i]
        $y = 57 + ($i * 34)
        $label = New-Object System.Windows.Forms.Label
        $label.Text = $preset.Name
        $label.Location = [System.Drawing.Point]::new(16, ($y + 4))
        $label.Size = New-Object System.Drawing.Size(150, 22)
        $dialog.Controls.Add($label)

        $nameBox = New-Object System.Windows.Forms.TextBox
        $nameBox.Location = New-Object System.Drawing.Point(170, $y)
        $nameBox.Size = New-Object System.Drawing.Size(155, 24)
        $dialog.Controls.Add($nameBox)

        $modifierBox = New-Object System.Windows.Forms.ComboBox
        $modifierBox.DropDownStyle = 'DropDownList'
        $modifierBox.Location = New-Object System.Drawing.Point(336, $y)
        $modifierBox.Size = New-Object System.Drawing.Size(118, 24)
        [void]$modifierBox.Items.AddRange([string[]]@($script:modifierOptions.Keys))
        $keyBox = New-Object System.Windows.Forms.ComboBox
        $keyBox.DropDownStyle = 'DropDownList'
        $keyBox.Location = New-Object System.Drawing.Point(464, $y)
        $keyBox.Size = New-Object System.Drawing.Size(80, 24)
        [void]$keyBox.Items.AddRange([string[]]$script:keyOptions)

        $shortcut = $script:settings[$preset.Size]
        $nameBox.Text = if ($shortcut -and $shortcut.Name) { [string]$shortcut.Name } else { $preset.Name }
        $modifier = if ($shortcut -and $shortcut.Modifier) { [string]$shortcut.Modifier } else { 'Ctrl+Alt' }
        $key = if ($shortcut -and $shortcut.Key) { [string]$shortcut.Key } else { 'None' }
        $modifierBox.SelectedItem = $modifier
        $keyBox.SelectedItem = $key
        if ($modifierBox.SelectedIndex -lt 0) { $modifierBox.SelectedItem = 'Ctrl+Alt' }
        if ($keyBox.SelectedIndex -lt 0) { $keyBox.SelectedItem = 'None' }
        $dialog.Controls.Add($modifierBox)
        $dialog.Controls.Add($keyBox)
        $rows += ,@($preset.Size, $preset.Name, $nameBox, $modifierBox, $keyBox)
    }

    $save = New-Object System.Windows.Forms.Button
    $save.Text = 'Save'
    $save.DialogResult = [System.Windows.Forms.DialogResult]::OK
    $save.Location = New-Object System.Drawing.Point(394, 238)
    $save.Size = New-Object System.Drawing.Size(82, 28)
    $cancel = New-Object System.Windows.Forms.Button
    $cancel.Text = 'Cancel'
    $cancel.DialogResult = [System.Windows.Forms.DialogResult]::Cancel
    $cancel.Location = New-Object System.Drawing.Point(484, 238)
    $cancel.Size = New-Object System.Drawing.Size(82, 28)
    $dialog.AcceptButton = $save
    $dialog.CancelButton = $cancel
    $dialog.Controls.Add($save)
    $dialog.Controls.Add($cancel)

    if ($dialog.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) {
        $newSettings = @{}
        $used = @{}
        foreach ($row in $rows) {
            $size = $row[0]; $presetName = $row[1]; $shortcutName = $row[2].Text.Trim()
            $modifier = [string]$row[3].SelectedItem; $key = [string]$row[4].SelectedItem
            if (-not $shortcutName) { $shortcutName = $presetName }
            if ($key -eq 'None') {
                $newSettings[$size] = @{ Name = $shortcutName; Modifier = $modifier; Key = $key }
                continue
            }
            $combo = "$modifier+$key"
            if ($used.ContainsKey($combo)) {
                [System.Windows.Forms.MessageBox]::Show("Shortcut $combo is assigned more than once.", 'QuickRes') | Out-Null
                $dialog.Dispose()
                return
            }
            $used[$combo] = $true
            $newSettings[$size] = @{ Name = $shortcutName; Modifier = $modifier; Key = $key }
        }
        $script:settings = $newSettings
        Save-Settings
    }
    $dialog.Dispose()
}

$script:notify = New-Object System.Windows.Forms.NotifyIcon
$script:notify.Text = 'QuickRes'
try { $script:notify.Icon = New-Object System.Drawing.Icon((Join-Path $script:appDir 'icon.ico')) }
catch { $script:notify.Icon = [System.Drawing.SystemIcons]::Information }
$menu = New-Object System.Windows.Forms.ContextMenuStrip
$script:resolutionItems = @()
for ($i = 0; $i -lt $script:presets.Count; $i++) {
    $preset = $script:presets[$i]
    $item = New-Object System.Windows.Forms.ToolStripMenuItem
    $item.Text = $preset.Name
    $item.Tag = $preset.Size
    $sizeArg = $preset.Size
    $handler = {
        $parts = ([string]$sizeArg).Split(' ')
        Start-Process -FilePath $script:nircmdPath -ArgumentList @('setdisplay', $parts[0], $parts[1], $parts[2]) -WindowStyle Hidden -Wait
    }.GetNewClosure()
    $item.Add_Click($handler)
    [void]$menu.Items.Add($item)
    $script:resolutionItems += $item
}
$script:monitorItem = New-Object System.Windows.Forms.ToolStripMenuItem
$script:monitorItem.Text = 'Integrated Monitor (checking...)'
$script:monitorItem.Enabled = $false
$script:monitorItem.Add_Click({ Invoke-MonitorToggle })
[void]$menu.Items.Add($script:monitorItem)
$menu.Add_Opening({ Update-MonitorMenuItem })
[void]$menu.Items.Add((New-Object System.Windows.Forms.ToolStripSeparator))
$settingsItem = New-Object System.Windows.Forms.ToolStripMenuItem
$settingsItem.Text = 'Configure shortcuts...'
$settingsItem.Add_Click({ Show-ShortcutSettings })
[void]$menu.Items.Add($settingsItem)
$exitItem = New-Object System.Windows.Forms.ToolStripMenuItem
$exitItem.Text = 'Exit'
$exitItem.Add_Click({ $script:notify.Visible = $false; [System.Windows.Forms.Application]::Exit() })
[void]$menu.Items.Add($exitItem)
$script:notify.ContextMenuStrip = $menu
$script:notify.Visible = $true
$script:monitorTimer = New-Object System.Windows.Forms.Timer
$script:monitorTimer.Interval = 500
$script:monitorTimer.Add_Tick({
    if ($script:monitorRefreshRunning) {
        Complete-MonitorRefresh
    } elseif (((Get-Date) - $script:monitorLastRefresh).TotalSeconds -ge 30) {
        Start-MonitorRefresh
    }
})
$script:monitorTimer.Start()
Start-MonitorRefresh
$script:window.CreateControl()
Register-ConfiguredHotkeys
Update-MenuLabels
try {
    [System.Windows.Forms.Application]::Run($script:window)
} finally {
    foreach ($id in $script:registeredIds) { [QuickResHotkeyForm]::UnregisterHotKey($script:window.Handle, $id) | Out-Null }
    $script:monitorTimer.Stop()
    $script:monitorTimer.Dispose()
    if ($script:monitorRefreshRunning) { $script:monitorPowerShell.Stop() }
    if ($script:monitorPowerShell) { $script:monitorPowerShell.Dispose() }
    $script:notify.Visible = $false
    $script:notify.Dispose()
    if ($script:ownsInstanceMutex) { $script:instanceMutex.ReleaseMutex() }
    $script:instanceMutex.Dispose()
}


