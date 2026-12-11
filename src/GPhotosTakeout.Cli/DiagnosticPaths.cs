using System.ComponentModel;
using System.Diagnostics;
using System.Runtime.InteropServices;
using GPhotosTakeout.Core.Albums;
using GPhotosTakeout.Core.Pipeline;
using Microsoft.Win32.SafeHandles;

namespace GPhotosTakeout.Cli;

internal static class DiagnosticPaths
{
    internal static void Validate(IEnumerable<string> inputs, string output, string? report, string? log)
    {
        var protectedPaths = inputs.Append(Path.Combine(output, ResumeJournal.FileName))
            .Append(Path.Combine(output, AlbumManifestCollector.FileName)).ToList();
        foreach (var path in new[] { report, log }.OfType<string>())
        {
            if (protectedPaths.Any(other => SameFile(path, other)))
                throw new IOException($"Report and log paths must be separate from the inputs, journal, album manifest and each other: {path}");
            protectedPaths.Add(path);
        }
    }

    private static bool SameFile(string first, string second)
    {
        var a = ResolvePath(Path.GetFullPath(first));
        var b = ResolvePath(Path.GetFullPath(second));
        if (string.Equals(a, b, OperatingSystem.IsWindows() ? StringComparison.OrdinalIgnoreCase : StringComparison.Ordinal))
            return true;
        if (!File.Exists(a) || !File.Exists(b) || new FileInfo(a).Length != new FileInfo(b).Length)
            return false;

        // Different names can refer to the same existing file through hard links.
        if (OperatingSystem.IsWindows())
            return WindowsFileId(a) == WindowsFileId(b);

        // BSD and GNU test both implement -ef using the device and inode.
        using var test = Process.Start(new ProcessStartInfo("/usr/bin/test")
        {
            UseShellExecute = false,
            ArgumentList = { a, "-ef", b },
        }) ?? throw new IOException("Could not check file identity.");
        test.WaitForExit();
        return test.ExitCode switch
        {
            0 => true,
            1 => false,
            _ => throw new IOException("Could not check file identity."),
        };
    }

    // Resolve parent links too, including when the destination itself does not exist yet.
    private static string ResolvePath(string path)
    {
        var parent = Path.GetDirectoryName(path);
        if (parent is null) return path;
        var resolved = Path.Combine(ResolvePath(parent), Path.GetFileName(path));
        FileSystemInfo info = Directory.Exists(resolved) ? new DirectoryInfo(resolved) : new FileInfo(resolved);
        return info.LinkTarget is null ? resolved : info.ResolveLinkTarget(true)!.FullName;
    }

    private static (uint Volume, uint High, uint Low) WindowsFileId(string path)
    {
        using var handle = File.OpenHandle(path, options: FileOptions.None, share: FileShare.ReadWrite | FileShare.Delete);
        if (!GetFileInformationByHandle(handle, out var info))
            throw new Win32Exception(Marshal.GetLastWin32Error());
        return (info.Volume, info.High, info.Low);
    }

    // Identity fields in the Win32 BY_HANDLE_FILE_INFORMATION structure.
    [StructLayout(LayoutKind.Explicit, Size = 52)]
    private struct FileInformation
    {
        [FieldOffset(28)] public uint Volume;
        [FieldOffset(44)] public uint High;
        [FieldOffset(48)] public uint Low;
    }

    [DllImport("kernel32.dll", SetLastError = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool GetFileInformationByHandle(SafeFileHandle file, out FileInformation information);
}
