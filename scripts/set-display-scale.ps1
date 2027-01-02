# Sets the scale of the primary display, as the Settings app does, for the layer test in CI.
# Windows has no documented call for it: these are the two that Settings uses.
param([Parameter(Mandatory)][int]$Percent)
$ErrorActionPreference = 'Stop'

Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;

public static class DisplayScale {
    static readonly int[] Steps = { 100, 125, 150, 175, 200, 225, 250, 300, 350, 400, 450, 500 };
    const uint OnlyActivePaths = 2;

    [DllImport("user32.dll")] static extern int GetDisplayConfigBufferSizes(uint flags, out uint paths, out uint modes);
    [DllImport("user32.dll")] static extern int QueryDisplayConfig(uint flags, ref uint paths, byte[] path, ref uint modes, byte[] mode, IntPtr topology);
    [DllImport("user32.dll")] static extern int DisplayConfigGetDeviceInfo(byte[] packet);
    [DllImport("user32.dll")] static extern int DisplayConfigSetDeviceInfo(byte[] packet);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern bool EnumDisplaySettingsW(string device, int index, byte[] mode);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int ChangeDisplaySettingsW(byte[] mode, uint flags);

    static void Check(int result, string what) {
        if (result != 0) throw new Exception(what + " failed: " + result);
    }

    static byte[] Packet(int type, int size, byte[] source) {
        var packet = new byte[size];
        BitConverter.GetBytes(type).CopyTo(packet, 0);
        BitConverter.GetBytes(size).CopyTo(packet, 4);
        Array.Copy(source, 0, packet, 8, 12);
        return packet;
    }

    // High scales are only offered on a screen with enough pixels for them.
    public static string Enlarge() {
        byte[] best = null;
        long most = 0;
        for (int i = 0; ; i++) {
            var mode = new byte[220];
            BitConverter.GetBytes((ushort)220).CopyTo(mode, 68);
            if (!EnumDisplaySettingsW(null, i, mode)) break;
            long pixels = (long)BitConverter.ToUInt32(mode, 172) * BitConverter.ToUInt32(mode, 176);
            if (BitConverter.ToUInt32(mode, 168) == 32 && pixels > most) { most = pixels; best = mode; }
        }
        if (best == null) throw new Exception("no display mode");
        Check(ChangeDisplaySettingsW(best, 0), "ChangeDisplaySettings");
        return BitConverter.ToUInt32(best, 172) + "x" + BitConverter.ToUInt32(best, 176);
    }

    public static string Set(int percent) {
        uint paths, modes;
        Check(GetDisplayConfigBufferSizes(OnlyActivePaths, out paths, out modes), "GetDisplayConfigBufferSizes");
        var path = new byte[72 * paths];
        Check(QueryDisplayConfig(OnlyActivePaths, ref paths, path, ref modes, new byte[64 * modes], IntPtr.Zero), "QueryDisplayConfig");
        // Steps are counted from the recommended scale, which is `-lowest` steps above 100%.
        var get = Packet(-3, 32, path);
        Check(DisplayConfigGetDeviceInfo(get), "reading the scale");
        int lowest = BitConverter.ToInt32(get, 20), highest = BitConverter.ToInt32(get, 28);
        int step = Array.IndexOf(Steps, percent) + lowest;
        if (step < lowest || step > highest) throw new Exception(percent + "% is not offered, the highest is " + Steps[highest - lowest] + "%");
        var set = Packet(-4, 24, path);
        BitConverter.GetBytes(step).CopyTo(set, 20);
        Check(DisplayConfigSetDeviceInfo(set), "setting the scale");
        return percent + "%";
    }
}
'@

Write-Host "screen $([DisplayScale]::Enlarge())"
Start-Sleep -Seconds 2
Write-Host "scale $([DisplayScale]::Set($Percent))"
Start-Sleep -Seconds 3
