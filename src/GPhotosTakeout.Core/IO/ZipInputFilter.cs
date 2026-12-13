namespace GPhotosTakeout.Core.IO;

/// <summary>Result of splitting user-supplied paths into ZIPs and everything else.</summary>
public sealed record ZipSplit(IReadOnlyList<string> Zips, IReadOnlyList<string> Rejected);

/// <summary>Pure filter for files added through the UI (picker or drag and drop).</summary>
public static class ZipInputFilter
{
    /// <summary>Paths ending in ".zip" (any case) are kept; every other path is reported as rejected.</summary>
    public static ZipSplit Split(IEnumerable<string> paths)
    {
        ArgumentNullException.ThrowIfNull(paths);
        var zips = new List<string>();
        var rejected = new List<string>();
        foreach (var p in paths)
            (p.EndsWith(".zip", StringComparison.OrdinalIgnoreCase) ? zips : rejected).Add(p);
        return new ZipSplit(zips, rejected);
    }
}
