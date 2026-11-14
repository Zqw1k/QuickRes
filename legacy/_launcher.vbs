Set fso = CreateObject("Scripting.FileSystemObject")
folder = fso.GetParentFolderName(WScript.ScriptFullName)
script = folder & "\_tray_temp.ps1"
CreateObject("WScript.Shell").Run "powershell.exe -STA -ExecutionPolicy Bypass -NoProfile -WindowStyle Hidden -File """ & script & """", 0, False
