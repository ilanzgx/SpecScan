using System.Runtime.Intrinsics.X86;
using LibreHardwareMonitor.Hardware;

sealed class AmdDdr4Reader
{
    private delegate bool ReadPci(uint device, uint register, out uint value);
    private delegate bool WritePci(uint device, uint register, uint value);

    private readonly ReadPci readPci;
    private readonly WritePci writePci;
    private readonly Func<int, bool> waitPci;
    private readonly Action releasePci;

    private AmdDdr4Reader(ReadPci readPci, WritePci writePci, Func<int, bool> waitPci, Action releasePci)
    {
        this.readPci = readPci;
        this.writePci = writePci;
        this.waitPci = waitPci;
        this.releasePci = releasePci;
    }

    public static AmdDdr4Reader? Create()
    {
        if (!OperatingSystem.IsWindows() || !X86Base.IsSupported)
            return null;

        var vendor = X86Base.CpuId(0, 0);
        if (vendor.Eax < 1 || vendor.Ebx != 0x68747541 || vendor.Edx != 0x69746E65 || vendor.Ecx != 0x444D4163)
            return null;

        int signature = X86Base.CpuId(1, 0).Eax;
        int family = (signature >> 8) & 0xF;
        int extendedFamily = (signature >> 20) & 0xFF;
        int model = ((signature >> 12) & 0xF0) | ((signature >> 4) & 0xF);
        if (family != 0xF || extendedFamily != 8 || model is not (0x01 or 0x08 or 0x11 or 0x18))
            return null;

        // Reuse the driver and PCI mutex owned by the pinned LibreHardwareMonitor version.
        var assembly = typeof(Computer).Assembly;
        var ring = assembly.GetType("LibreHardwareMonitor.Hardware.Ring0");
        var mutexes = assembly.GetType("LibreHardwareMonitor.Hardware.Mutexes");
        var read = ring?.GetMethod("ReadPciConfig")?.CreateDelegate<ReadPci>();
        var write = ring?.GetMethod("WritePciConfig")?.CreateDelegate<WritePci>();
        var wait = mutexes?.GetMethod("WaitPciBus")?.CreateDelegate<Func<int, bool>>();
        var release = mutexes?.GetMethod("ReleasePciBus")?.CreateDelegate<Action>();
        return read is not null && write is not null && wait is not null && release is not null
            ? new AmdDdr4Reader(read, write, wait, release)
            : null;
    }

    public Ddr4Registers? Read()
    {
        if (!waitPci(10))
            return null;

        try
        {
            if (!readPci(0, 0, out uint hostBridge) || (hostBridge & 0xFFFF) != 0x1022)
                return null;

            return ReadChannel(0) ?? ReadChannel(0x100000);
        }
        finally
        {
            releasePci();
        }
    }

    private Ddr4Registers? ReadChannel(uint offset)
    {
        if (!ReadSmn(0x50200 + offset, out uint config) || (config & 0x7F) is < 12 or > 75)
            return null;

        return ReadSmn(0x50204 + offset, out uint timing1) && ReadSmn(0x50208 + offset, out uint timing2)
            ? new Ddr4Registers(config, timing1, timing2)
            : null;
    }

    private bool ReadSmn(uint address, out uint value)
    {
        value = 0;
        // PCI 0x60 selects the SMN address; the controller data at 0x64 is only read.
        return writePci(0, 0x60, address) && readPci(0, 0x64, out value);
    }
}

record Ddr4Registers(uint config, uint timing1, uint timing2);
