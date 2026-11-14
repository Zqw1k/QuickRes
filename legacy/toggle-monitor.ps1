param(
    [Parameter(Mandatory = $true)]
    [ValidateSet('Enable', 'Disable')]
    [string]$Action
)

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms

try {
    $identity = [System.Security.Principal.WindowsIdentity]::GetCurrent()
    $principal = New-Object System.Security.Principal.WindowsPrincipal($identity)
    if (-not $principal.IsInRole([System.Security.Principal.WindowsBuiltInRole]::Administrator)) {
        throw 'Administrator permission is required to change a Plug and Play device.'
    }

    $devices = @(Get-PnpDevice -Class Monitor | Where-Object { $_.FriendlyName -eq 'Integrated Monitor' })
    if ($devices.Count -eq 0) {
        throw 'The Integrated Monitor device could not be found.'
    }
    if ($devices.Count -gt 1) {
        throw 'More than one device is named Integrated Monitor. No device was changed.'
    }

    $device = $devices[0]
    if ($Action -eq 'Disable') {
        if ($device.Problem -eq 22) { exit 0 }
        if ($device.Status -ne 'OK') {
            throw "The device is not ready to disable (status: $($device.Status))."
        }
        Disable-PnpDevice -InstanceId $device.InstanceId -Confirm:$false
    } else {
        if ($device.Problem -ne 22) {
            if ($device.Status -eq 'OK') { exit 0 }
            throw "The device is not in the disabled state (status: $($device.Status))."
        }
        Enable-PnpDevice -InstanceId $device.InstanceId -Confirm:$false
    }
} catch {
    [System.Windows.Forms.MessageBox]::Show(
        $_.Exception.Message,
        'QuickRes - Integrated Monitor',
        [System.Windows.Forms.MessageBoxButtons]::OK,
        [System.Windows.Forms.MessageBoxIcon]::Error
    ) | Out-Null
    exit 1
}
