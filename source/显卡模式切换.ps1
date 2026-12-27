# 显卡模式切换.ps1
# 由计划任务 SleepScreenTool-GpuMode 以管理员身份运行（无需每次 UAC）
# 支持：
#   - 热切换（双显三模设备）：通过系统原生控制台的 GPU 脚本，或通用 PnP 启停显示适配器，无需重启
#   - 重启切换（UniWill UEFI OemDisplayMode 方式）
#   - plan：仅检测，输出 current/igpu/dgpu 动作供主程序选择确认文案
param([string]$Mode)

$ErrorActionPreference = 'Stop'
$logFile = Join-Path $env:TEMP 'SleepScreenTool.gpu.log'
$reqFile = Join-Path $env:TEMP 'SleepScreenTool.gpumode'
$resFile = Join-Path $env:TEMP 'SleepScreenTool.gpu.result'
$planFile = Join-Path $env:TEMP 'SleepScreenTool.gpu.plan'
$channelCacheFile = Join-Path $env:TEMP 'SleepScreenTool.gpu.channels'

function Write-GpuLog([string]$msg) {
    try {
        $line = '[' + (Get-Date -Format 'HH:mm:ss') + '] ' + $msg + "`r`n"
        [System.IO.File]::AppendAllText($logFile, $line, [System.Text.Encoding]::UTF8)
    } catch { }
}

function Write-Result([string]$s) {
    try {
        $clean = ($s -replace "`r", ' ' -replace "`n", ' ')
        [System.IO.File]::WriteAllText($resFile, $clean, [System.Text.Encoding]::UTF8)
    } catch { }
}

function Get-DisplayRoleFromName([string]$name) {
    if ($name -match '(?i)nvidia') { return 'discrete' }
    if ($name -match '(?i)intel') {
        if ($name -match '(?i)arc\s*a\d') { return 'discrete' }
        return 'integrated'
    }
    if ($name -match '(?i)amd|radeon') {
        if ($name -match '(?i)radeon\s*(\(tm\)\s*)?(rx|pro)|firepro') { return 'discrete' }
        return 'integrated'
    }
    return 'other'
}

function Get-ActiveDisplayRoles {
    $roles = @()
    try {
        $vcs = @(Get-CimInstance Win32_VideoController -ErrorAction SilentlyContinue)
        foreach ($vc in $vcs) {
            $w = 0
            $h = 0
            try { $w = [int]$vc.CurrentHorizontalResolution } catch { }
            try { $h = [int]$vc.CurrentVerticalResolution } catch { }
            if ($w -gt 0 -and $h -gt 0) {
                $roles += (Get-DisplayRoleFromName ([string]$vc.Name))
            }
        }
    } catch { }
    return $roles
}

function Get-GpuDevices {
    $out = New-Object System.Collections.ArrayList
    try {
        $devs = Get-CimInstance Win32_PnPEntity -Filter "PNPClass='Display'" -ErrorAction SilentlyContinue
    } catch {
        $devs = @()
    }
    foreach ($d in $devs) {
        $name = [string]$d.Name
        $role = Get-DisplayRoleFromName $name
        $status = 'OK'
        if ([int]$d.ConfigManagerErrorCode -ne 0) { $status = 'Error' }
        $problem = ''
        if ([int]$d.ConfigManagerErrorCode -eq 22) { $problem = 'CM_PROB_DISABLED' }
        elseif ([int]$d.ConfigManagerErrorCode -eq 45) { $problem = 'CM_PROB_PHANTOM' }
        $obj = [pscustomobject]@{
            Name       = $name
            InstanceId = [string]$d.DeviceID
            Role       = $role
            Status     = $status
            Present    = [bool]$d.Present
            Problem    = $problem
        }
        [void]$out.Add($obj)
    }
    return $out.ToArray()
}

function Find-NativeGpuScripts {
    $res = @{
        disable_dgpu = ''
        enable_dgpu  = ''
        disable_igpu = ''
        enable_igpu  = ''
        source       = ''
    }
    try {
        if (Test-Path -LiteralPath $channelCacheFile) {
            $age = (Get-Date) - (Get-Item -LiteralPath $channelCacheFile).LastWriteTime
            if ($age.TotalHours -lt 24) {
                $lines = [System.IO.File]::ReadAllLines($channelCacheFile, [System.Text.Encoding]::UTF8)
                foreach ($line in $lines) {
                    if ($line -match '^([a-z_]+)=(.*)$') {
                        $res[$Matches[1]] = $Matches[2]
                    }
                }
                return $res
            }
        }
    } catch { }
    $roots = New-Object System.Collections.Generic.List[string]
    $bases = @($env:ProgramFiles, ${env:ProgramFiles(x86)}, $env:ProgramData)
    foreach ($base in $bases) {
        if (-not $base) { continue }
        $oem = Join-Path $base 'OEM'
        if (Test-Path -LiteralPath $oem) { $roots.Add($oem) }
        try {
            Get-ChildItem -LiteralPath $base -Directory -ErrorAction SilentlyContinue |
                Where-Object { $_.Name -match '(?i)Control\s*Center|Gaming\s*Center|Armoury|Legion|OMEN|Alienware|Predator|NitroSense|MSI\s*Center|Dragon\s*Center|Uniwill|Tongfang|机械|控制台|Nitro' } |
                ForEach-Object { $roots.Add($_.FullName) }
        } catch { }
    }
    foreach ($key in @(
        'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\*',
        'HKLM:\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\*',
        'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*'
    )) {
        try {
            Get-ItemProperty $key -ErrorAction SilentlyContinue | ForEach-Object {
                $n = [string]$_.DisplayName
                $loc = [string]$_.InstallLocation
                if ($loc -and $n -match '(?i)Control\s*Center|Gaming\s*Center|Armoury|Legion|OMEN|Alienware|Predator|NitroSense|MSI\s*Center|Dragon\s*Center|Uniwill|Tongfang|机械|控制台|电竞' -and $loc -notmatch '(?i)NVIDIA|Realtek|Intel|AMD|Driver|Framework') {
                    if (Test-Path -LiteralPath $loc) { $roots.Add($loc) }
                }
            }
        } catch { }
    }
    $seen = @{}
    foreach ($root in ($roots | Select-Object -Unique)) {
        if (-not (Test-Path -LiteralPath $root)) { continue }
        try {
            $files = Get-ChildItem -LiteralPath $root -Recurse -File -Filter '*.ps1' -Depth 6 -ErrorAction SilentlyContinue |
                Where-Object { $_.Name -match '(?i)gpu|display|mux|graphic' }
        } catch { continue }
        foreach ($f in $files) {
            if ($seen.ContainsKey($f.FullName)) { continue }
            $seen[$f.FullName] = $true
            $n = $f.Name.ToLowerInvariant()
            if (($n -match '^disable.*(dgpu|discrete|nv|nvidia)') -and (-not $res.disable_dgpu)) {
                $res.disable_dgpu = $f.FullName
            } elseif (($n -match '^enable.*(dgpu|discrete|nv|nvidia)') -and (-not $res.enable_dgpu)) {
                $res.enable_dgpu = $f.FullName
            } elseif (($n -match '^disable.*igpu') -and (-not $res.disable_igpu)) {
                $res.disable_igpu = $f.FullName
            } elseif (($n -match '^enable.*igpu') -and (-not $res.enable_igpu)) {
                $res.enable_igpu = $f.FullName
            }
            if ($res.disable_dgpu -or $res.enable_dgpu -or $res.disable_igpu -or $res.enable_igpu) {
                $res.source = $root
            }
        }
    }
    try {
        $cache = @(
            ('disable_dgpu=' + $res.disable_dgpu),
            ('enable_dgpu=' + $res.enable_dgpu),
            ('disable_igpu=' + $res.disable_igpu),
            ('enable_igpu=' + $res.enable_igpu),
            ('source=' + $res.source)
        )
        [System.IO.File]::WriteAllText($channelCacheFile, ($cache -join "`r`n") + "`r`n", [System.Text.Encoding]::UTF8)
    } catch { }
    return $res
}

function Test-UefiSupport {
    try {
        $c = Get-CimClass -Namespace root\WMI -ClassName AcpiTest_MULong -ErrorAction SilentlyContinue
        if ($c) { return $true }
    } catch { }
    return $false
}

function Get-GpuPlan {
    $devs = @(Get-GpuDevices)
    $ig = $devs | Where-Object { $_.Role -eq 'integrated' -and $_.Present } | Select-Object -First 1
    $dg = $devs | Where-Object { $_.Role -eq 'discrete' -and $_.Present } | Select-Object -First 1
    $native = Find-NativeGpuScripts
    $hasUefi = Test-UefiSupport

    $cur = 'unknown'
    $activeRoles = @(Get-ActiveDisplayRoles)
    if ($activeRoles -contains 'integrated') {
        # 核显正在输出画面：不可能是独显直连；独显可用则为混合模式，否则为核显模式
        if ($dg -and $dg.Status -eq 'OK') { $cur = 'hybrid' } else { $cur = 'igpu' }
    } elseif ($activeRoles -contains 'discrete') {
        # 只有独显在输出画面 => 独显直连
        $cur = 'dgpu'
    } elseif ($ig -and $dg) {
        if ($ig.Status -eq 'OK' -and $dg.Status -eq 'OK') { $cur = 'hybrid' }
        elseif ($ig.Status -eq 'OK') { $cur = 'igpu' }
        elseif ($dg.Status -eq 'OK') { $cur = 'dgpu' }
    } elseif ($ig) {
        if ($ig.Status -eq 'OK') { $cur = 'igpu' }
    } elseif ($dg) {
        if ($dg.Status -eq 'OK') { $cur = 'dgpu' }
    }

    $igAct = 'unsupported'
    $igWhy = '未检测到可切换的双显卡'
    if ($cur -eq 'dgpu') {
        if ($hasUefi) { $igAct = 'reboot'; $igWhy = 'uefi' }
        else { $igWhy = '当前为独显直连，未找到切回核显模式的重启通道' }
    } elseif ($cur -eq 'igpu') {
        $igAct = 'same'
        $igWhy = '当前已是核显模式'
    } elseif ($cur -eq 'hybrid') {
        $igAct = 'hot'
        if ($native.disable_dgpu) { $igWhy = 'native' } else { $igWhy = 'pnp' }
    } elseif ($ig -and -not $dg -and $ig.Status -eq 'OK') {
        $igAct = 'same'
        $igWhy = '当前已是核显模式'
    } elseif (-not $ig) {
        $igWhy = '未检测到核显'
    } elseif (-not $dg) {
        $igWhy = '未检测到独立显卡，且核显当前被禁用'
    } else {
        $igWhy = '未检测到可用的核显切换通道'
    }

    $dgAct = 'unsupported'
    $dgWhy = '未检测到可切换的双显卡'
    if ($cur -eq 'dgpu') {
        $dgAct = 'same'
        $dgWhy = '当前已是独显直连'
    } elseif ($native.disable_igpu) {
        $dgAct = 'hot'
        $dgWhy = 'native'
    } elseif (-not $dg) {
        if ($hasUefi) { $dgAct = 'reboot'; $dgWhy = 'uefi' }
        else { $dgWhy = '未检测到独立显卡或 UEFI 切换通道' }
    } elseif ($hasUefi) {
        $dgAct = 'reboot'
        $dgWhy = 'uefi'
    } elseif ($cur -eq 'igpu' -or $cur -eq 'hybrid') {
        $dgWhy = '此设备未找到免重启独显直连通道'
    } else {
        $dgWhy = '未检测到可用的独显直连通道'
    }

    return [pscustomobject]@{
        current      = $cur
        igpu         = $igAct
        dgpu         = $dgAct
        reason_igpu  = $igWhy
        reason_dgpu  = $dgWhy
        channel_igpu = $native.disable_dgpu
        channel_dgpu = $native.disable_igpu
    }
}

function Invoke-Native([string]$path) {
    if (-not $path) { return $false }
    Write-GpuLog ('调用原生控制台脚本: ' + $path)
    try {
        & $path
        return $true
    } catch {
        Write-GpuLog ('原生控制台脚本失败，回退通用 PnP: ' + $_.Exception.Message)
        return $false
    }
}

function Invoke-HotMode([string]$target) {
    $devs = @(Get-GpuDevices)
    $ig = $devs | Where-Object { $_.Role -eq 'integrated' -and $_.Present } | Select-Object -First 1
    $dg = $devs | Where-Object { $_.Role -eq 'discrete' -and $_.Present } | Select-Object -First 1
    $native = Find-NativeGpuScripts

    if ($target -eq 'hot_igpu') {
        $activeRoles = @(Get-ActiveDisplayRoles)
        if ($activeRoles -contains 'discrete' -and -not ($activeRoles -contains 'integrated')) {
            throw '当前为独显直连（独显正在输出画面），不能热禁用独显，请使用重启切换'
        }
        if (-not $ig) { throw '未检测到核显，无法切换到核显模式' }
        if (-not $dg) {
            if ($ig.Status -eq 'OK') { return 'same' }
            throw '未检测到可用的独立显卡可关闭'
        }
        if ($dg.Status -ne 'OK' -and $ig.Status -eq 'OK') { return 'same' }
        if ($ig.Status -ne 'OK') {
            $done = Invoke-Native $native.enable_igpu
            if (-not $done) { Enable-PnpDevice -InstanceId $ig.InstanceId -Confirm:$false -ErrorAction Stop }
            Start-Sleep -Milliseconds 1000
        }
        if ($dg.Status -eq 'OK') {
            $done = Invoke-Native $native.disable_dgpu
            if (-not $done) {
                Write-GpuLog ('通用 PnP 禁用独显: ' + $dg.InstanceId)
                Disable-PnpDevice -InstanceId $dg.InstanceId -Confirm:$false -ErrorAction Stop
            }
        }
        Start-Sleep -Milliseconds 1500
        $after = @(Get-GpuDevices)
        $ig2 = $after | Where-Object { $_.InstanceId -eq $ig.InstanceId } | Select-Object -First 1
        $dg2 = $after | Where-Object { $_.InstanceId -eq $dg.InstanceId } | Select-Object -First 1
        $igOk = ($ig2 -and $ig2.Status -eq 'OK')
        $dgOk = ($dg2 -and $dg2.Present -and $dg2.Status -eq 'OK')
        if ($igOk -and (-not $dgOk)) { return 'ok' }
        throw '切换后状态校验失败，请检查设备管理器'
    }

    if ($target -eq 'hot_dgpu') {
        if (-not $dg) { throw '未检测到独立显卡，无法切换到独显直连' }
        if (-not $ig) {
            if ($dg.Status -eq 'OK') { return 'same' }
            throw '未检测到核显，且独显当前被禁用'
        }
        if ($ig.Status -ne 'OK' -and $dg.Status -eq 'OK') { return 'same' }
        if ($dg.Status -ne 'OK') {
            $done = Invoke-Native $native.enable_dgpu
            if (-not $done) {
                Write-GpuLog ('通用 PnP 启用独显: ' + $dg.InstanceId)
                Enable-PnpDevice -InstanceId $dg.InstanceId -Confirm:$false -ErrorAction Stop
            }
            Start-Sleep -Milliseconds 1500
        }
        $devs = @(Get-GpuDevices)
        $dg = $devs | Where-Object { $_.InstanceId -eq $dg.InstanceId } | Select-Object -First 1
        $ig = $devs | Where-Object { $_.InstanceId -eq $ig.InstanceId } | Select-Object -First 1
        if (-not $dg -or $dg.Status -ne 'OK') { throw '启用独立显卡失败' }
        $done = Invoke-Native $native.disable_igpu
        if (-not $done) {
            if (-not $native.disable_igpu) {
                throw '此设备未找到免重启独显直连通道，请使用重启切换'
            }
            Write-GpuLog ('通用 PnP 禁用核显: ' + $ig.InstanceId)
            Disable-PnpDevice -InstanceId $ig.InstanceId -Confirm:$false -ErrorAction Stop
        }
        Start-Sleep -Milliseconds 1500
        $after = @(Get-GpuDevices)
        $ig2 = $after | Where-Object { $_.InstanceId -eq $ig.InstanceId } | Select-Object -First 1
        $dg2 = $after | Where-Object { $_.InstanceId -eq $dg.InstanceId } | Select-Object -First 1
        $dgOk = ($dg2 -and $dg2.Status -eq 'OK')
        $igOk = ($ig2 -and $ig2.Present -and $ig2.Status -eq 'OK')
        if ($dgOk -and (-not $igOk)) { return 'ok' }
        throw '切换后状态校验失败，请检查设备管理器'
    }

    throw ('未知热切换目标: ' + $target)
}

function Invoke-UefiReboot([string]$targetMode) {
    try {
        $devs = @(Get-GpuDevices)
        $dg = $devs | Where-Object { $_.Role -eq 'discrete' -and $_.Present } | Select-Object -First 1
        if ($dg -and $dg.Status -ne 'OK') {
            $native = Find-NativeGpuScripts
            $done = Invoke-Native $native.enable_dgpu
            if (-not $done) { Enable-PnpDevice -InstanceId $dg.InstanceId -Confirm:$false -ErrorAction Stop }
            Start-Sleep -Milliseconds 1000
        }
    } catch {
        Write-GpuLog ('重启前恢复独显失败（忽略）: ' + $_.Exception.Message)
    }

    Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class UefiApi {
    [DllImport("advapi32.dll", SetLastError = true)]
    public static extern bool OpenProcessToken(IntPtr processHandle, uint desiredAccess, out IntPtr tokenHandle);
    [DllImport("advapi32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
    public static extern bool LookupPrivilegeValueW(string systemName, string name, out LUID luid);
    [DllImport("advapi32.dll", SetLastError = true)]
    public static extern bool AdjustTokenPrivileges(IntPtr tokenHandle, bool disableAllPrivileges, ref TOKEN_PRIVILEGES newState, uint bufferLength, IntPtr previousState, IntPtr returnLength);
    [DllImport("kernel32.dll")]
    public static extern IntPtr GetCurrentProcess();
    [DllImport("kernel32.dll", SetLastError = true)]
    public static extern bool CloseHandle(IntPtr handle);
    [DllImport("kernel32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
    public static extern uint GetFirmwareEnvironmentVariableW(string name, string guid, byte[] buffer, uint size);
    [DllImport("kernel32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
    public static extern bool SetFirmwareEnvironmentVariableW(string name, string guid, byte[] buffer, uint size);

    [StructLayout(LayoutKind.Sequential)]
    public struct LUID { public uint LowPart; public int HighPart; }
    [StructLayout(LayoutKind.Sequential)]
    public struct TOKEN_PRIVILEGES { public uint PrivilegeCount; public LUID Luid; public uint Attributes; }

    public static void EnablePrivilege() {
        IntPtr token;
        if (!OpenProcessToken(GetCurrentProcess(), 0x28, out token))
            throw new Exception("OpenProcessToken failed: " + Marshal.GetLastWin32Error());
        try {
            LUID luid;
            if (!LookupPrivilegeValueW(null, "SeSystemEnvironmentPrivilege", out luid))
                throw new Exception("LookupPrivilegeValueW failed: " + Marshal.GetLastWin32Error());
            TOKEN_PRIVILEGES tp = new TOKEN_PRIVILEGES();
            tp.PrivilegeCount = 1;
            tp.Luid = luid;
            tp.Attributes = 2;
            if (!AdjustTokenPrivileges(token, false, ref tp, 0, IntPtr.Zero, IntPtr.Zero))
                throw new Exception("AdjustTokenPrivileges failed: " + Marshal.GetLastWin32Error());
        } finally {
            CloseHandle(token);
        }
    }
}
'@
    [UefiApi]::EnablePrivilege()
    $guid = '{9F33F85C-13CA-4FD1-9C4A-96217722C593}'
    $buf = New-Object byte[] 512
    $varName = 'OemMagicVariable'
    $n = [UefiApi]::GetFirmwareEnvironmentVariableW($varName, $guid, $buf, 512)
    if ($n -eq 0) {
        $varName = 'UniWillVariable'
        $n = [UefiApi]::GetFirmwareEnvironmentVariableW($varName, $guid, $buf, 512)
    }
    if ($n -le 98) {
        throw ('读取 UEFI 变量失败或长度不足: var=' + $varName + ' len=' + $n + ' err=' + [Runtime.InteropServices.Marshal]::GetLastWin32Error())
    }
    $old = $buf[98]
    $target = if ($targetMode -eq 'igpu') { 2 } else { 1 }
    Write-GpuLog ('UEFI 变量=' + $varName + ' 长度=' + $n + ' 旧值=' + $old + ' 新值=' + $target)
    $buf[98] = [byte]$target
    if (-not [UefiApi]::SetFirmwareEnvironmentVariableW($varName, $guid, $buf, [uint32]$n)) {
        throw ('写入 UEFI 变量失败: err=' + [Runtime.InteropServices.Marshal]::GetLastWin32Error())
    }
    Write-GpuLog 'UEFI 变量写入成功，直接重启（不做运行时 ACPI 实时切换）'
    Write-Result ('ok:' + $targetMode)
    Start-Sleep -Milliseconds 200
    Write-GpuLog '执行重启 shutdown /r /t 0'
    Start-Process -FilePath 'shutdown.exe' -ArgumentList '/r','/t','0' -WindowStyle Hidden
}

# ===== 入口 =====
try {
    if ($Mode -eq 'plan') {
        $plan = Get-GpuPlan
        $lines = @(
            ('current=' + $plan.current),
            ('igpu=' + $plan.igpu),
            ('dgpu=' + $plan.dgpu),
            ('reason_igpu=' + $plan.reason_igpu),
            ('reason_dgpu=' + $plan.reason_dgpu),
            ('channel_igpu=' + $plan.channel_igpu),
            ('channel_dgpu=' + $plan.channel_dgpu)
        )
        [System.IO.File]::WriteAllText($planFile, ($lines -join "`r`n") + "`r`n", [System.Text.Encoding]::UTF8)
        exit 0
    }

    if (-not $Mode) {
        if (Test-Path -LiteralPath $reqFile) {
            $Mode = (Get-Content -LiteralPath $reqFile -Raw -Encoding ASCII).Trim()
        }
    }
    if (-not $Mode) { throw '未找到模式参数' }
    $Mode = $Mode.ToLowerInvariant()
    $who = [Security.Principal.WindowsIdentity]::GetCurrent().Name
    $isAdmin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltinRole]::Administrator)
    Write-GpuLog ('开始 mode=' + $Mode + ' user=' + $who + ' admin=' + $isAdmin)

    if ($Mode -eq 'noop') { Write-GpuLog 'noop 测试结束'; Write-Result 'ok:noop'; exit 0 }
    if ($Mode -eq 'read') {
        $plan = Get-GpuPlan
        $lines = @(
            ('current=' + $plan.current),
            ('igpu=' + $plan.igpu),
            ('dgpu=' + $plan.dgpu)
        )
        [System.IO.File]::WriteAllText($planFile, ($lines -join "`r`n") + "`r`n", [System.Text.Encoding]::UTF8)
        exit 0
    }

    switch ($Mode) {
        'hot_igpu' { $r = Invoke-HotMode $Mode; Write-GpuLog ('热切换结果: ' + $r); Write-Result ('ok:' + $r); exit 0 }
        'hot_dgpu' { $r = Invoke-HotMode $Mode; Write-GpuLog ('热切换结果: ' + $r); Write-Result ('ok:' + $r); exit 0 }
        'igpu'     { Invoke-UefiReboot 'igpu'; exit 0 }
        'dgpu'     { Invoke-UefiReboot 'dgpu'; exit 0 }
        default    { throw ('未知模式: ' + $Mode) }
    }
} catch {
    $msg = $_.Exception.Message
    Write-GpuLog ('失败: ' + $msg)
    Write-Result ('err:' + $msg)
    exit 1
}
