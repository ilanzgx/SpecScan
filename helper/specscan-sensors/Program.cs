using System.Diagnostics;
using System.Text.Json;
using LibreHardwareMonitor.Hardware;

int? parentPid = null;
bool streamMode = false;
string? outPath = null;

for (int i = 0; i < args.Length; i++)
{
    if (args[i] == "--stream")
        streamMode = true;
    else if (args[i] == "--parent-pid" && i + 1 < args.Length && int.TryParse(args[i + 1], out int pid))
    {
        parentPid = pid;
        i++;
    }
    else if (args[i] == "--out" && i + 1 < args.Length)
    {
        outPath = args[i + 1];
        i++;
    }
}

string? tmpPath = null;
if (!streamMode)
{
    if (string.IsNullOrWhiteSpace(outPath))
    {
        var localAppData = Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData);
        outPath = Path.Combine(localAppData, "SpecScan", "sensors.json");
    }
    Directory.CreateDirectory(Path.GetDirectoryName(outPath)!);
    tmpPath = outPath + ".tmp";
}

var computer = new Computer
{
    IsCpuEnabled = true,
    IsMotherboardEnabled = true,
    IsControllerEnabled = true,
    IsGpuEnabled = true,
};

computer.Open();

var ddr4Reader = AmdDdr4Reader.Create();
Ddr4Registers? memoryTimings = null;
long nextMemoryRead = 0;

try
{
    while (true)
    {
        if (parentPid.HasValue && !IsProcessAlive(parentPid.Value))
            break;

        double? cpuTemp = null;
        double? cpuPower = null;
        double? cpuVcore = null;
        double? cpuClock = null;
        double? gpuTemp = null;
        var moboTemps = new List<TempEntry>();
        var fans = new List<FanEntry>();
        var cpuCores = new List<CpuCoreEntry>();

        foreach (var hw in computer.Hardware)
        {
            UpdateRecursive(hw);
            CollectRecursive(hw, ref cpuTemp, ref cpuPower, ref cpuVcore, ref cpuClock, ref gpuTemp, moboTemps, fans, cpuCores);
        }

        var now = Environment.TickCount64;
        if (ddr4Reader is not null && now >= nextMemoryRead)
        {
            memoryTimings = ddr4Reader.Read();
            nextMemoryRead = now + 5000;
        }

        var payload = new SensorPayload(
            DateTimeOffset.UtcNow.ToUnixTimeSeconds(),
            cpuTemp,
            cpuPower,
            cpuVcore,
            cpuClock,
            gpuTemp,
            moboTemps,
            fans,
            cpuCores,
            memoryTimings
        );

        var json = JsonSerializer.Serialize(payload);

        if (streamMode)
        {
            try
            {
                Console.Out.WriteLine(json);
                Console.Out.Flush();
            }
            catch
            {
                break;
            }
        }
        else if (outPath is not null && tmpPath is not null)
        {
            File.WriteAllText(tmpPath, json);
            File.Move(tmpPath, outPath, overwrite: true);
        }

        Thread.Sleep(1000);
    }
}
finally
{
    computer.Close();
    if (tmpPath is not null)
    {
        try { if (File.Exists(tmpPath)) File.Delete(tmpPath); } catch { }
    }
}

static bool IsProcessAlive(int pid)
{
    try
    {
        using var p = Process.GetProcessById(pid);
        return !p.HasExited;
    }
    catch
    {
        return false;
    }
}

static void UpdateRecursive(IHardware hw)
{
    hw.Update();
    foreach (var sub in hw.SubHardware)
        UpdateRecursive(sub);
}

static void CollectRecursive(
    IHardware hw,
    ref double? cpuTemp,
    ref double? cpuPower,
    ref double? cpuVcore,
    ref double? cpuClock,
    ref double? gpuTemp,
    List<TempEntry> moboTemps,
    List<FanEntry> fans,
    List<CpuCoreEntry> cpuCores)
{
    if (hw.HardwareType == HardwareType.Cpu)
        CollectCpuCores(hw, cpuCores);

    foreach (var s in hw.Sensors)
    {
        if (s.Value is null || !float.IsFinite(s.Value.Value))
            continue;

        double val = s.Value.Value;
        string nameLower = s.Name.ToLowerInvariant();

        if (hw.HardwareType == HardwareType.Cpu)
        {
            if (s.SensorType == SensorType.Temperature && val > 0 && val < 130)
            {
                if (cpuTemp is null || nameLower.Contains("tctl") || nameLower.Contains("tdie") || nameLower.Contains("package"))
                    cpuTemp = val;
            }
            else if (s.SensorType == SensorType.Power && nameLower.Contains("package"))
            {
                cpuPower = val;
            }
            else if (s.SensorType == SensorType.Voltage && val > 0.2 && val < 2.2)
            {
                if (nameLower is "cpu core" or "core (svi2 tfn)" or "core (svi3 tfn)" or "vcore")
                    cpuVcore = val;
            }
            else if (s.SensorType == SensorType.Clock && val > 100 && val <= 9000 && !nameLower.Contains("bus"))
            {
                cpuClock = cpuClock.HasValue ? Math.Max(cpuClock.Value, val) : val;
            }
        }
        else if (hw.HardwareType is HardwareType.GpuAmd or HardwareType.GpuNvidia or HardwareType.GpuIntel)
        {
            if (s.SensorType == SensorType.Temperature && val > 0 && val < 130 && gpuTemp is null)
                gpuTemp = val;
            else if (s.SensorType == SensorType.Fan && val >= 0)
                fans.Add(new FanEntry($"GPU {s.Name}", val, FindMatchingControl(hw, s.Name)));
        }
        else
        {
            if (s.SensorType == SensorType.Fan && val >= 0)
            {
                fans.Add(new FanEntry(s.Name, val, FindMatchingControl(hw, s.Name)));
            }
            else if (s.SensorType == SensorType.Temperature && val > 5 && val < 125)
            {
                if (moboTemps.Count < 6)
                    moboTemps.Add(new TempEntry(s.Name, val));
            }
            else if (s.SensorType == SensorType.Voltage && cpuVcore is null && nameLower.Contains("vcore") && val > 0.2 && val < 2.2)
            {
                cpuVcore = val;
            }
        }
    }

    foreach (var sub in hw.SubHardware)
        CollectRecursive(sub, ref cpuTemp, ref cpuPower, ref cpuVcore, ref cpuClock, ref gpuTemp, moboTemps, fans, cpuCores);
}

static void CollectCpuCores(IHardware hardware, List<CpuCoreEntry> output)
{
    var cores = new SortedDictionary<int, (double? Clock, double? Multiplier)>();
    double? bus = null;
    foreach (var sensor in hardware.Sensors)
    {
        if (sensor.SensorType is not (SensorType.Clock or SensorType.Factor))
            continue;

        if (sensor.SensorType == SensorType.Clock && sensor.Name == "Bus Speed")
        {
            if (sensor.Value is >= 20 and <= 500)
                bus = sensor.Value;
            continue;
        }

        var name = sensor.Name.AsSpan();
        if (name.StartsWith("CPU ", StringComparison.Ordinal))
            name = name[4..];
        int core = 1;
        if (!name.SequenceEqual("Core") &&
            (!name.StartsWith("Core #", StringComparison.Ordinal) || !int.TryParse(name[6..], out core) || core < 1))
            continue;

        cores.TryGetValue(core, out var entry);
        if (sensor.SensorType == SensorType.Clock && sensor.Value is > 100 and <= 7500)
            entry.Clock = sensor.Value;
        if (sensor.SensorType == SensorType.Factor && sensor.Value is > 0 and <= 200)
            entry.Multiplier = sensor.Value;
        cores[core] = entry;
    }

    var package = hardware.Identifier.ToString();
    foreach (var (core, reading) in cores)
        output.Add(new CpuCoreEntry(package, core, reading.Clock, bus, reading.Multiplier));
}

static double? FindMatchingControl(IHardware hw, string fanName)
{
    foreach (var ctrl in hw.Sensors)
    {
        if (ctrl.SensorType == SensorType.Control && ctrl.Value is not null && float.IsFinite(ctrl.Value.Value))
        {
            if (string.Equals(ctrl.Name, fanName, StringComparison.OrdinalIgnoreCase)
                || ctrl.Name.Contains(fanName, StringComparison.OrdinalIgnoreCase))
            {
                return Math.Clamp(ctrl.Value.Value, 0.0, 100.0);
            }
        }
    }
    return null;
}

record FanEntry(string name, double rpm, double? duty_pct);
record TempEntry(string name, double celsius);
record CpuCoreEntry(string package, int core, double? clock_mhz, double? bus_mhz, double? multiplier);
record SensorPayload(
    long timestamp_unix,
    double? cpu_temp_c,
    double? cpu_power_w,
    double? cpu_vcore_v,
    double? cpu_clock_mhz,
    double? gpu_temp_c,
    List<TempEntry> mobo_temps,
    List<FanEntry> fans,
    List<CpuCoreEntry> cpu_cores,
    Ddr4Registers? memory_timings
);
